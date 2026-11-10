// Copyright 2025 Google LLC
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use clap::Parser;
use proto_serialization_traits::{FromProto, ToProto};
use protobuf::{Parse, Serialize};
use std::collections::HashMap;
use std::hint::black_box;
use std::rc::Rc;
use std::time::Duration;

use accumulator_traits::CiphertextAccumulator;
use aggregation_config::AggregationConfig;
use ahe_traits::AheBase;
use client_traits::Client;
use decryptor::DecryptorState;
use default_accumulator::{CiphertextAccumulatorState, DefaultCiphertextAccumulator};
use default_client::DefaultClient;
use default_verifier::{DefaultVerifier, VerifierState};
use kahe_traits::KaheBase;
use messages::{
    CiphertextContribution, DecryptionRequestContribution, DecryptorPublicKey,
    FinalizedPartialDecryption, PartialDecryptionRequest,
};
use shell_kahe::ShellKahe;
use shell_parameters::create_shell_configs;
use shell_vahe::ShellVahe;
use single_decryptor::SingleDecryptor;
use testing_utils::{generate_random_nonce, generate_random_unsigned_vector};
use verifier_traits::Verifier;

const DEFAULT_ID: &str = "default";
const CONTEXT_STRING: &[u8] = b"benchmark_context_string";

#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
pub struct Args {
    /// Input length.
    #[arg(short = 'l', long, default_value_t = 100)]
    pub input_length: usize,

    /// Input domain, i.e. each client submits a vector in [0,t]^l.
    #[arg(short = 't', long, default_value_t = 10)]
    pub input_domain: u64,

    /// Max number of clients.
    #[arg(short = 'n', long, default_value_t = 1_000)]
    pub max_num_clients: usize,

    /// Number of iterations.
    #[arg(long, default_value_t = 1_000)]
    pub n_iterations: usize,

    /// Handler to benchmark.
    #[arg(long, default_value_t = String::from("decryptor_partial_decryption"))]
    pub handler: String,

    /// Actual contributions for the complete-path experiment.
    #[arg(long, default_value_t = 32)]
    pub actual_clients: usize,

    /// Verification batch size. One uses the individual verifier.
    #[arg(long, default_value_t = 32)]
    pub batch_size: usize,

    /// Contributions carrying another client's proof in the experiment.
    #[arg(long, default_value_t = 0)]
    pub invalid_clients: usize,

    /// Positions of invalid contributions in the complete-path experiment.
    #[arg(long, default_value = "prefix", value_parser = ["prefix", "suffix", "spread"])]
    pub invalid_pattern: String,
}

fn bench<Inputs>(args: &Args, setup: fn(&Args) -> Inputs, run: fn(&mut Inputs) -> ()) -> Duration {
    let n_iterations = args.n_iterations;
    let mut inputs = setup(args);
    let t = std::time::Instant::now();
    for _ in 0..n_iterations {
        run(&mut inputs);
    }
    let duration = t.elapsed();
    duration / (n_iterations as u32)
}

pub fn match_and_bench(args: &Args) -> Duration {
    match args.handler.as_str() {
        "experiment" => run_experiment(args),
        "client" => bench(args, setup_client, run_client),
        "decryptor_partial_decryption" => {
            bench(args, setup_decryptor_partial_decryption, run_decryptor_partial_decryption)
        }
        "verifier_verify_client_message" => {
            bench(args, setup_verifier_verify_client_message, run_verifier_verify_client_message)
        }
        "server_handle_client_message" => {
            bench(args, setup_server_handle_client_message, run_server_handle_client_message)
        }
        "server_recover_aggregation_result" => bench(
            args,
            setup_server_recover_aggregation_result,
            run_server_recover_aggregation_result,
        ),
        _ => panic!("Unsupported handler: {}", args.handler),
    }
}

fn run_experiment(args: &Args) -> Duration {
    use std::time::Instant;
    assert!(args.actual_clients > 1 && args.actual_clients <= args.max_num_clients);
    assert!(args.invalid_clients < args.actual_clients && args.batch_size > 0);
    let start = Instant::now();
    let mut inputs = setup_base(args);
    let setup_time = start.elapsed();
    let setup_bytes = inputs
        .public_key
        .to_proto(inputs.verifier.vahe.as_ref())
        .unwrap()
        .serialize()
        .unwrap()
        .len();
    let mut messages = Vec::new();
    let generation_start = Instant::now();
    for id in 0..args.actual_clients {
        let values = vec![(id as u64 % args.input_domain) + 1; args.input_length];
        messages.push(
            inputs
                .client
                .create_client_message(
                    &HashMap::from([(DEFAULT_ID, values.as_slice())]),
                    &inputs.public_key,
                    &(id as u64).to_be_bytes(),
                )
                .unwrap(),
        );
    }
    let generation_time = generation_start.elapsed();
    let invalid: Vec<_> = (0..args.actual_clients)
        .map(|id| match args.invalid_pattern.as_str() {
            "prefix" => id < args.invalid_clients,
            "suffix" => id >= args.actual_clients - args.invalid_clients,
            "spread" => {
                id * args.invalid_clients / args.actual_clients
                    != (id + 1) * args.invalid_clients / args.actual_clients
            }
            _ => unreachable!(),
        })
        .collect();
    let donor = invalid.iter().rposition(|bad| !bad).unwrap();
    let other_proof = messages[donor].proof.clone();
    for (message, bad) in messages.iter_mut().zip(&invalid) {
        if *bad {
            message.proof = other_proof.clone();
        }
    }
    let encoding_start = Instant::now();
    let encoded: Vec<_> = messages
        .iter()
        .map(|message| message.to_proto(&inputs.client).unwrap().serialize().unwrap())
        .collect();
    let client_bytes: usize = encoded.iter().map(Vec::len).sum();
    let proof_bytes = messages[0].proof.to_proto(()).unwrap().serialize().unwrap().len();
    #[cfg(feature = "upstream_baseline")]
    let proof_format = "linear";
    #[cfg(not(feature = "upstream_baseline"))]
    let proof_format = match messages[0]
        .proof
        .to_proto(())
        .unwrap()
        .proofs()
        .get(0)
        .unwrap()
        .lip_proof()
        .version()
    {
        0 => "linear",
        2 => "linear_dense",
        _ => panic!("Unsupported proof encoding in benchmark"),
    };
    drop(messages);
    let mut ciphertexts = Vec::new();
    let mut contributions = Vec::new();
    for wire in encoded {
        let proto = messages_rust_proto::ClientMessage::parse(&wire).unwrap();
        let message = messages::ClientMessage::from_proto(proto, &inputs.client).unwrap();
        let (ciphertext, contribution) = inputs.accumulator.split_client_message(message).unwrap();
        ciphertexts.push(ciphertext);
        contributions.push(contribution);
    }
    let verifier_bytes: usize = contributions
        .iter()
        .map(|contribution| {
            contribution.to_proto(&inputs.verifier).unwrap().serialize().unwrap().len()
        })
        .sum();
    let encoding_time = encoding_start.elapsed();
    let verify_start = Instant::now();
    let mut decisions = Vec::new();
    let mut latency_ms = Vec::new();
    let mut remaining = contributions.into_iter();
    loop {
        let batch: Vec<_> = remaining.by_ref().take(args.batch_size).collect();
        if batch.is_empty() {
            break;
        }
        let count = batch.len();
        if args.batch_size == 1 {
            for contribution in batch {
                decisions.push(
                    inputs
                        .verifier
                        .verify_and_include(contribution, &mut inputs.verifier_state)
                        .is_ok(),
                );
            }
        } else {
            #[cfg(feature = "upstream_baseline")]
            panic!("Upstream baseline supports batch size one");
            #[cfg(not(feature = "upstream_baseline"))]
            for verified in inputs.verifier.verify_batch(batch) {
                decisions.push(
                    verified.is_some_and(|verified| {
                        verified.include(&mut inputs.verifier_state).is_ok()
                    }),
                );
            }
        }
        latency_ms
            .extend(std::iter::repeat(verify_start.elapsed().as_secs_f64() * 1000.0).take(count));
    }
    let verify_time = verify_start.elapsed();
    let expected: Vec<_> = invalid.iter().map(|bad| !bad).collect();
    assert_eq!(decisions, expected);
    let mut expected_sum = 0;
    for (id, (ciphertext, valid)) in ciphertexts.into_iter().zip(&decisions).enumerate() {
        if *valid {
            expected_sum += (id as u64 % args.input_domain) + 1;
            inputs
                .accumulator
                .accumulate_ciphertext_contribution(ciphertext, &mut inputs.accumulator_state)
                .unwrap();
        }
    }
    let request = inputs.verifier.create_partial_decryption_request(inputs.verifier_state).unwrap();
    let request_bytes = request.to_proto(&inputs.verifier).unwrap().serialize().unwrap().len();
    let response = inputs
        .decryptor
        .handle_partial_decryption_request(request, &mut inputs.decryptor_state)
        .unwrap();
    let response_bytes =
        response.to_proto((&inputs.client, None)).unwrap().serialize().unwrap().len();
    let result = inputs
        .accumulator
        .recover_aggregation_result(
            &inputs.accumulator_state,
            &FinalizedPartialDecryption { partial_decryption_sum: response.partial_decryption },
        )
        .unwrap();
    assert_eq!(result[DEFAULT_ID], vec![expected_sum; args.input_length]);
    let elapsed = start.elapsed();
    let p95 = latency_ms[(95 * latency_ms.len()).div_ceil(100) - 1];
    println!("{{\"proof_format\":\"{}\",\"actual_clients\":{},\"max_clients\":{},\"length\":{},\"batch_size\":{},\"invalid_clients\":{},\"accepted\":{},\"setup_ms\":{},\"generation_ms\":{},\"encoding_ms\":{},\"verification_ms\":{},\"queue_p95_ms\":{},\"total_ms\":{},\"setup_bytes\":{},\"client_bytes\":{},\"proof_bytes\":{},\"verifier_bytes\":{},\"request_bytes\":{},\"response_bytes\":{}}}",
        proof_format, args.actual_clients, args.max_num_clients, args.input_length, args.batch_size, args.invalid_clients,
        decisions.iter().filter(|valid| **valid).count(), setup_time.as_secs_f64() * 1000.0,
        generation_time.as_secs_f64() * 1000.0, encoding_time.as_secs_f64() * 1000.0,
        verify_time.as_secs_f64() * 1000.0, p95, elapsed.as_secs_f64() * 1000.0,
        setup_bytes, client_bytes, proof_bytes, verifier_bytes, request_bytes, response_bytes);
    elapsed
}

// Common inputs that are shared by all benchmarks.

struct BaseInputs {
    client: DefaultClient<ShellKahe, ShellVahe>,
    decryptor: SingleDecryptor<ShellVahe>,
    decryptor_state: DecryptorState<ShellVahe>,
    accumulator: DefaultCiphertextAccumulator<ShellKahe, ShellVahe>,
    accumulator_state: CiphertextAccumulatorState<ShellKahe, ShellVahe>,
    verifier: DefaultVerifier<ShellVahe>,
    verifier_state: VerifierState<ShellVahe>,
    public_key: DecryptorPublicKey<ShellVahe>,
}

fn setup_base(args: &Args) -> BaseInputs {
    // Create common configs and seeds. Prepare enough public polynomials to
    // accomodate the input length.
    let default_id = DEFAULT_ID.to_string();
    let aggregation_config = AggregationConfig {
        vector_lengths_and_bounds: HashMap::from([(
            default_id,
            (args.input_length as isize, args.input_domain as i64),
        )]),
        max_number_of_decryptors: 1,
        max_number_of_clients: args.max_num_clients as i64,
        max_decryptor_dropouts: 0,
        key_id: b"benchmark".to_vec(),
    };
    let (kahe_config, ahe_config) = create_shell_configs(&aggregation_config).unwrap();

    // Create common KAHE/VAHE instances.
    let kahe = Rc::new(ShellKahe::new(kahe_config.clone(), CONTEXT_STRING).unwrap());
    let vahe = Rc::new(ShellVahe::new(ahe_config.clone(), CONTEXT_STRING).unwrap());

    // Create client.
    let client =
        DefaultClient::new_with_randomly_generated_seed(Rc::clone(&kahe), Rc::clone(&vahe))
            .unwrap();

    // Create decryptor.
    let mut decryptor_state = DecryptorState::default();
    let decryptor = SingleDecryptor::new_with_randomly_generated_seed(Rc::clone(&vahe)).unwrap();

    // Create accumulator.
    let accumulator =
        DefaultCiphertextAccumulator { kahe: Rc::clone(&kahe), vahe: Rc::clone(&vahe) };
    let accumulator_state = CiphertextAccumulatorState::default();

    // Create verifier.
    let verifier = DefaultVerifier { vahe: Rc::clone(&vahe) };
    let verifier_state = VerifierState::default();

    // Decryptor generates public key share via setup contribution.
    let public_key = decryptor.create_public_key(&mut decryptor_state).unwrap();

    BaseInputs {
        client,
        decryptor,
        decryptor_state,
        accumulator,
        accumulator_state,
        verifier,
        verifier_state,
        public_key,
    }
}

// Client benchmarks.

struct ClientInputs {
    client: DefaultClient<ShellKahe, ShellVahe>,
    public_key: DecryptorPublicKey<ShellVahe>,
    plaintext: <ShellKahe as KaheBase>::Plaintext,
    nonce: Vec<u8>,
}

fn setup_client(args: &Args) -> ClientInputs {
    let inputs = setup_base(args);
    let input_values = generate_random_unsigned_vector(args.input_length, args.input_domain);
    let plaintext = HashMap::from([(DEFAULT_ID.to_string(), input_values)]);
    let nonce = generate_random_nonce();
    ClientInputs { client: inputs.client, public_key: inputs.public_key, plaintext, nonce }
}

fn run_client(inputs: &mut ClientInputs) {
    let plaintext = ShellKahe::plaintext_as_slice(&inputs.plaintext);
    let res = inputs.client.create_client_message(
        black_box(&plaintext),
        black_box(&inputs.public_key),
        black_box(&inputs.nonce),
    );
    black_box(res).expect("Client contribution generation failed during benchmark");
}

// Accumulator benchmarks.

struct ServerInputs {
    accumulator: DefaultCiphertextAccumulator<ShellKahe, ShellVahe>,
    accumulator_state: CiphertextAccumulatorState<ShellKahe, ShellVahe>,
    ciphertext_contributions: Vec<CiphertextContribution<ShellKahe, ShellVahe>>,
}

struct VerifierInputs {
    verifier: DefaultVerifier<ShellVahe>,
    verifier_state: VerifierState<ShellVahe>,
    decryption_request_contributions: Vec<DecryptionRequestContribution<ShellVahe>>,
}

fn setup_verifier_verify_client_message(args: &Args) -> VerifierInputs {
    let inputs = setup_base(args);
    let mut decryption_request_contributions = vec![];
    for _ in 0..args.n_iterations {
        // Generates a plaintext and encrypts.
        let client_input_values =
            generate_random_unsigned_vector(args.input_length, args.input_domain);
        let client_plaintext_owned = HashMap::from([(DEFAULT_ID.to_string(), client_input_values)]);
        let client_plaintext = ShellKahe::plaintext_as_slice(&client_plaintext_owned);
        let nonce = generate_random_nonce();
        let client_message = inputs
            .client
            .create_client_message(&client_plaintext, &inputs.public_key, &nonce)
            .unwrap();
        let (_, decryption_request_contribution) =
            inputs.accumulator.split_client_message(client_message).unwrap();
        decryption_request_contributions.push(decryption_request_contribution);
    }
    decryption_request_contributions.sort_by(|a, b| a.nonce.cmp(&b.nonce));
    VerifierInputs {
        verifier: inputs.verifier,
        verifier_state: inputs.verifier_state,
        decryption_request_contributions,
    }
}

fn run_verifier_verify_client_message(inputs: &mut VerifierInputs) {
    inputs
        .verifier
        .verify_and_include(
            black_box(inputs.decryption_request_contributions.pop().unwrap()),
            black_box(&mut inputs.verifier_state),
        )
        .unwrap();

    // Prevent optimization (verifier state is updated in place)
    let _ = black_box(&mut inputs.verifier_state);
}

fn setup_server_handle_client_message(args: &Args) -> ServerInputs {
    let inputs = setup_base(args);
    let mut ciphertext_contributions = vec![];
    for _ in 0..args.n_iterations {
        // Generates a plaintext and encrypts.
        let client_input_values =
            generate_random_unsigned_vector(args.input_length, args.input_domain);
        let client_plaintext_owned = HashMap::from([(DEFAULT_ID.to_string(), client_input_values)]);
        let client_plaintext = ShellKahe::plaintext_as_slice(&client_plaintext_owned);
        let nonce = generate_random_nonce();
        let client_message = inputs
            .client
            .create_client_message(&client_plaintext, &inputs.public_key, &nonce)
            .unwrap();
        let (ciphertext_contribution, _) =
            inputs.accumulator.split_client_message(client_message).unwrap();
        ciphertext_contributions.push(ciphertext_contribution);
    }
    ServerInputs {
        accumulator: inputs.accumulator,
        accumulator_state: inputs.accumulator_state,
        ciphertext_contributions,
    }
}

fn run_server_handle_client_message(inputs: &mut ServerInputs) {
    inputs
        .accumulator
        .accumulate_ciphertext_contribution(
            black_box(inputs.ciphertext_contributions.pop().unwrap()),
            black_box(&mut inputs.accumulator_state),
        )
        .unwrap(); // unwrap to check that we are not measuring the time to produce an error.

    // Prevent optimization (accumulator state is updated in place)
    let _ = black_box(&mut inputs.accumulator_state);
}

struct ServerRecoverInputs {
    accumulator: DefaultCiphertextAccumulator<ShellKahe, ShellVahe>,
    accumulator_state: CiphertextAccumulatorState<ShellKahe, ShellVahe>,
    finalized_partial_decryption: FinalizedPartialDecryption<ShellVahe>,
}

fn setup_server_recover_aggregation_result(args: &Args) -> ServerRecoverInputs {
    let mut inputs = setup_base(args);

    // Client generates a plaintext and encrypts.
    let client_input_values = generate_random_unsigned_vector(args.input_length, args.input_domain);
    let client_plaintext_owned = HashMap::from([(DEFAULT_ID.to_string(), client_input_values)]);
    let client_plaintext = ShellKahe::plaintext_as_slice(&client_plaintext_owned);
    let nonce = generate_random_nonce();
    let client_message =
        inputs.client.create_client_message(&client_plaintext, &inputs.public_key, &nonce).unwrap();

    // Accumulator splits the client message.
    let (ciphertext_contribution, decryption_request_contribution) =
        inputs.accumulator.split_client_message(client_message).unwrap();

    // Verifier handles its part.
    inputs
        .verifier
        .verify_and_include(decryption_request_contribution, &mut inputs.verifier_state)
        .unwrap();

    // Accumulator handles its part.
    inputs
        .accumulator
        .accumulate_ciphertext_contribution(ciphertext_contribution, &mut inputs.accumulator_state)
        .unwrap();

    // Verifier creates the partial decryption request.
    let pd_ct = inputs.verifier.create_partial_decryption_request(inputs.verifier_state).unwrap();

    // Decryptor creates partial decryption.
    let pd = inputs
        .decryptor
        .handle_partial_decryption_request(pd_ct, &mut inputs.decryptor_state)
        .unwrap();

    // Accumulator handles the partial decryption.
    let finalized_pd = FinalizedPartialDecryption { partial_decryption_sum: pd.partial_decryption };

    ServerRecoverInputs {
        accumulator: inputs.accumulator,
        accumulator_state: inputs.accumulator_state,
        finalized_partial_decryption: finalized_pd,
    }
}

fn run_server_recover_aggregation_result(inputs: &mut ServerRecoverInputs) {
    let res = inputs
        .accumulator
        .recover_aggregation_result(
            black_box(&inputs.accumulator_state),
            black_box(&inputs.finalized_partial_decryption),
        )
        .unwrap();
    let _ = black_box(res); // Prevent optimization.
}

// Decryptor benchmarks.

struct DecryptorInputs {
    decryptor: SingleDecryptor<ShellVahe>,
    decryptor_state: DecryptorState<ShellVahe>,
    partial_decryption_request: PartialDecryptionRequest<ShellVahe>,
}

fn setup_decryptor_partial_decryption(args: &Args) -> DecryptorInputs {
    let mut inputs = setup_base(args);
    // Generates a plaintext and encrypts.
    let client_input_values = generate_random_unsigned_vector(args.input_length, args.input_domain);
    let client_plaintext_owned = HashMap::from([(DEFAULT_ID.to_string(), client_input_values)]);
    let client_plaintext = ShellKahe::plaintext_as_slice(&client_plaintext_owned);
    let nonce = generate_random_nonce();
    let client_message =
        inputs.client.create_client_message(&client_plaintext, &inputs.public_key, &nonce).unwrap();

    // Accumulator splits the client message.
    let (ciphertext_contribution, decryption_request_contribution) =
        inputs.accumulator.split_client_message(client_message).unwrap();

    // The accumulator and verifier each handle their part of the client message.
    inputs
        .accumulator
        .accumulate_ciphertext_contribution(ciphertext_contribution, &mut inputs.accumulator_state)
        .unwrap();
    inputs
        .verifier
        .verify_and_include(decryption_request_contribution, &mut inputs.verifier_state)
        .unwrap();

    // Verifier creates the partial decryption request.
    let pd_ct = inputs.verifier.create_partial_decryption_request(inputs.verifier_state).unwrap();
    DecryptorInputs {
        decryptor: inputs.decryptor,
        decryptor_state: inputs.decryptor_state,
        partial_decryption_request: pd_ct,
    }
}

fn run_decryptor_partial_decryption(inputs: &mut DecryptorInputs) {
    let res = inputs
        .decryptor
        .handle_partial_decryption_request(
            black_box(inputs.partial_decryption_request.clone()),
            black_box(&mut inputs.decryptor_state),
        )
        .unwrap();
    let _ = black_box(res); // Prevent optimization.
}
