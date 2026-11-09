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

use curve25519_dalek::ristretto::{CompressedRistretto, RistrettoPoint};
use curve25519_dalek::scalar::Scalar;
use curve25519_dalek::traits::{IsIdentity, MultiscalarMul, VartimeMultiscalarMul};
use rand::Rng;
use std::iter;
use zk_traits::{
    LinearInnerProductProofStatement, LinearInnerProductProofWitness, Transcript,
    ZeroKnowledgeProver, ZeroKnowledgeVerifier,
};

mod compact_ip;
pub use compact_ip::CompactInnerProductProof;

#[derive(Clone)]
pub enum LinearInnerProductProof {
    Linear(LegacyLinearInnerProductProof),
    Compact(CompactInnerProductProof),
}

// Retained for reading and measuring the original wire format.
#[derive(Clone)]
#[allow(non_snake_case)]
pub struct LegacyLinearInnerProductProof {
    pub a_: Vec<Scalar>,
    pub delta_: Scalar,
    pub c_: Scalar,
    pub R: CompressedRistretto,
}

pub struct VerificationEquation {
    generator_scalars: Vec<Scalar>,
    value_scalar: Scalar,
    blinding_scalar: Scalar,
    scalars: Vec<Scalar>,
    points: Vec<RistrettoPoint>,
}

#[allow(non_snake_case)]
pub struct LinearInnerProductParameters {
    n: usize,
    F: RistrettoPoint,
    F_: RistrettoPoint,
    G: Vec<RistrettoPoint>,
    seed: Vec<u8>,
}

pub fn inner_product(a: &[Scalar], b: &[Scalar]) -> Scalar {
    let mut out = Scalar::ZERO;
    for i in 0..a.len() {
        out += a[i] * b[i];
    }
    out
}

fn generate_params(length: usize, parameter_seed: &[u8]) -> LinearInnerProductParameters {
    use sha3::Sha3_512;
    LinearInnerProductParameters {
        n: length,
        F: RistrettoPoint::hash_from_bytes::<Sha3_512>(&[parameter_seed, b"F"].concat()),
        F_: RistrettoPoint::hash_from_bytes::<Sha3_512>(&[parameter_seed, b"F_"].concat()),
        G: (0..length.next_power_of_two())
            .map(|i| {
                RistrettoPoint::hash_from_bytes::<Sha3_512>(
                    &[parameter_seed, format!("G{}", i).as_bytes()].concat(),
                )
            })
            .collect(),
        seed: parameter_seed.to_vec(),
    }
}

fn append_params_to_transcript(
    transcript: &mut impl Transcript,
    params: &LinearInnerProductParameters,
) {
    transcript.append_u64(b"n", params.n as u64);
    // We append the seed not the resulting params themselves because appending that many params
    // more than doubles the run time of both prove and verify.
    transcript.append_message(b"seed", &params.seed);
}

fn validate_and_append_point(
    transcript: &mut impl Transcript,
    label: &'static [u8],
    point: &CompressedRistretto,
) -> status::Status {
    use curve25519_dalek::traits::IsIdentity;

    if point.is_identity() {
        return Err(status::permission_denied("Proof verification failed"));
    } else {
        Ok(transcript.append_message(label, point.as_bytes()))
    }
}

pub struct LinearInnerProductProverVerifier {
    pub params: LinearInnerProductParameters,
}

impl LinearInnerProductProverVerifier {
    pub fn new(parameter_seed: &[u8], length: usize) -> Self {
        let params = generate_params(length, parameter_seed);
        Self { params }
    }

    #[allow(non_snake_case)]
    pub fn commit(
        &self,
        a: &[Scalar],
        randomness: Scalar,
    ) -> Result<CompressedRistretto, status::StatusError> {
        if a.len() != self.params.n {
            return Err(status::permission_denied(
                "Length of a doesnt match length specified at prover construction.",
            ));
        }
        let C = RistrettoPoint::multiscalar_mul(
            a.iter().chain(iter::once(&randomness)),
            self.params.G[..self.params.n].iter().chain(iter::once(&self.params.F_)),
        );
        Ok(C.compress())
    }

    #[allow(non_snake_case)]
    pub fn commit_partial(
        &self,
        a: &[Scalar],
        randomness: Scalar,
        start: usize,
        end: usize,
    ) -> Result<RistrettoPoint, status::StatusError> {
        if start > end || end > self.params.n {
            return Err(status::permission_denied(
                "End of range is beyond the size speicified at prover construction.",
            ));
        }
        if (end - start) != a.len() {
            return Err(status::permission_denied(
                "Length of a doesnt match the length of the specified range of generators.",
            ));
        }
        let C = RistrettoPoint::multiscalar_mul(
            a.iter().chain(iter::once(&randomness)),
            self.params.G[start..end].iter().chain(iter::once(&self.params.F_)),
        );
        Ok(C)
    }
}

impl LinearInnerProductProverVerifier {
    #[allow(non_snake_case)]
    pub fn prove_linear(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        witness: &LinearInnerProductProofWitness<Scalar>,
        transcript: &mut impl Transcript,
    ) -> Result<LinearInnerProductProof, status::StatusError> {
        if self.params.n != statement.n {
            return Err(status::permission_denied(
                "Number of generators doesnt match length in statement",
            ));
        }

        if witness.a.len() != statement.n {
            return Err(status::permission_denied(
                "Length of witness doesnt match length in statement",
            ));
        }
        if statement.b.len() != statement.n {
            return Err(status::permission_denied(
                "Length of vector b in statement doesnt match value for length in statement",
            ));
        }

        // Compute commitment to witness and claimed inner product
        let C = self.params.F * statement.c
            + statement
                .comm_a
                .decompress()
                .ok_or(status::permission_denied("Failed to decompress comm_a"))?;

        transcript.append_message(b"dom-sep", b"LinearInnerProductProof");
        // Append all public data to the transcript
        append_params_to_transcript(transcript, &self.params);
        for b_i in &statement.b {
            transcript.append_message(b"b_i", b_i.as_bytes());
        }

        // "Send" commitments to the verifier and "receive" challenge
        transcript.append_message(b"C", C.compress().as_bytes());

        // Sample mask and compute commitment to it and its inner product with public b
        let mut rng = rand::thread_rng();
        let r: Vec<_> = (0..witness.a.len()).map(|_| Scalar::random(&mut rng)).collect();
        let delta_r = Scalar::random(&mut rng);
        let comm_r = self.commit(&r, delta_r)?;

        let c_ = inner_product(&r, &statement.b);
        let R = self.params.F * c_
            + comm_r
                .decompress()
                .ok_or(status::permission_denied("Failed to decompress comm_r"))?;

        transcript.append_message(b"R", R.compress().as_bytes());

        let mut buf = [0u8; 64];
        transcript.challenge_bytes(b"x", &mut buf);
        let x = Scalar::from_bytes_mod_order_wide(&buf);
        let a_ =
            witness.a.iter().zip(r.iter().map(|ri| ri * x)).map(|(ai, rix)| ai + rix).collect();
        let delta_ = witness.delta_a + delta_r * x;
        Ok(LinearInnerProductProof::Linear(LegacyLinearInnerProductProof {
            a_: a_,
            delta_: delta_,
            c_: c_,
            R: R.compress(),
        }))
    }
}

impl LinearInnerProductProverVerifier {
    #[allow(non_snake_case)]
    fn prepare_linear(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        proof: &LegacyLinearInnerProductProof,
        transcript: &mut impl Transcript,
    ) -> Result<VerificationEquation, status::StatusError> {
        if self.params.n != statement.n {
            return Err(status::permission_denied(
                "Number of generators doesnt match length in statement",
            ));
        }

        if proof.a_.len() != statement.n {
            return Err(status::permission_denied(
                "Length of vector a in statement doesnt match value for length in statement",
            ));
        }

        if statement.b.len() != statement.n {
            return Err(status::permission_denied(
                "Length of vector b in statement doesnt match value for length in statement",
            ));
        }

        transcript.append_message(b"dom-sep", b"LinearInnerProductProof");
        // Append all public data to the transcript
        append_params_to_transcript(transcript, &self.params);
        for b_i in &statement.b {
            transcript.append_message(b"b_i", b_i.as_bytes());
        }

        // Combine witness commitment with its claimed inner product
        let C = self.params.F * statement.c
            + statement
                .comm_a
                .decompress()
                .ok_or(status::permission_denied("Proof verification failed"))?;

        // "Receive" proof from prover
        validate_and_append_point(transcript, b"C", &C.compress())?;
        validate_and_append_point(transcript, b"R", &proof.R)?;

        let R =
            proof.R.decompress().ok_or(status::permission_denied("Proof verification failed"))?;

        let mut buf = [0u8; 64];
        transcript.challenge_bytes(b"x", &mut buf);
        let x = Scalar::from_bytes_mod_order_wide(&buf);
        let mut generator_scalars = proof.a_.clone();
        generator_scalars.resize(self.params.G.len(), Scalar::ZERO);
        Ok(VerificationEquation {
            generator_scalars,
            value_scalar: inner_product(&proof.a_, &statement.b),
            blinding_scalar: proof.delta_,
            scalars: vec![-x, -Scalar::ONE],
            points: vec![R, C],
        })
    }

    pub fn prepare_verification(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        proof: &LinearInnerProductProof,
        transcript: &mut impl Transcript,
    ) -> Result<VerificationEquation, status::StatusError> {
        match proof {
            LinearInnerProductProof::Linear(proof) => {
                self.prepare_linear(statement, proof, transcript)
            }
            LinearInnerProductProof::Compact(proof) => {
                self.prepare_compact(statement, proof, transcript)
            }
        }
    }

    pub fn verify_equation(&self, equation: &VerificationEquation) -> status::Status {
        let result = RistrettoPoint::vartime_multiscalar_mul(
            equation
                .generator_scalars
                .iter()
                .chain([&equation.value_scalar, &equation.blinding_scalar])
                .chain(&equation.scalars),
            self.params.G.iter().chain([&self.params.F, &self.params.F_]).chain(&equation.points),
        );
        if !result.is_identity() {
            return Err(status::permission_denied("Proof verification failed at final check"));
        }
        Ok(())
    }

    /// Inputs have passed all per-proof checks. Each equation gets an independent random weight.
    pub fn verify_batch(&self, groups: &[Vec<VerificationEquation>]) -> Vec<bool> {
        if groups.len() <= 1 {
            return groups
                .iter()
                .map(|group| group.iter().all(|eq| self.verify_equation(eq).is_ok()))
                .collect();
        }
        let mut rng = rand::thread_rng();
        let mut combined = VerificationEquation {
            generator_scalars: vec![Scalar::ZERO; self.params.G.len()],
            value_scalar: Scalar::ZERO,
            blinding_scalar: Scalar::ZERO,
            scalars: Vec::new(),
            points: Vec::new(),
        };
        for equation in groups.iter().flatten() {
            let weight = Scalar::from(rng.gen::<u128>()) + Scalar::ONE;
            for (combined_scalar, scalar) in
                combined.generator_scalars.iter_mut().zip(&equation.generator_scalars)
            {
                *combined_scalar += weight * scalar;
            }
            combined.value_scalar += weight * equation.value_scalar;
            combined.blinding_scalar += weight * equation.blinding_scalar;
            combined.scalars.extend(equation.scalars.iter().map(|scalar| weight * scalar));
            combined.points.extend_from_slice(&equation.points);
        }
        if self.verify_equation(&combined).is_ok() {
            return vec![true; groups.len()];
        }
        // Small failed batches use exact checks to cap failure-localization overhead.
        if groups.len() <= 4 {
            return groups
                .iter()
                .map(|group| group.iter().all(|eq| self.verify_equation(eq).is_ok()))
                .collect();
        }
        let middle = groups.len() / 2;
        let mut accepted = self.verify_batch(&groups[..middle]);
        accepted.extend(self.verify_batch(&groups[middle..]));
        accepted
    }
}

impl
    ZeroKnowledgeProver<
        LinearInnerProductProofStatement<Scalar>,
        LinearInnerProductProofWitness<Scalar>,
    > for LinearInnerProductProverVerifier
{
    type Proof = LinearInnerProductProof;

    fn prove(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        witness: &LinearInnerProductProofWitness<Scalar>,
        transcript: &mut impl Transcript,
    ) -> Result<Self::Proof, status::StatusError> {
        self.prove_compact(statement, witness, transcript).map(LinearInnerProductProof::Compact)
    }
}

impl ZeroKnowledgeVerifier<LinearInnerProductProofStatement<Scalar>, LinearInnerProductProof>
    for LinearInnerProductProverVerifier
{
    fn verify(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        proof: &LinearInnerProductProof,
        transcript: &mut impl Transcript,
    ) -> status::Status {
        self.verify_equation(&self.prepare_verification(statement, proof, transcript)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use googletest::{gtest, verify_eq, verify_that};
    use merlin::Transcript as MerlinTranscript;
    use status_matchers_rs::status_is;

    #[test]
    fn compact_lengths_context_and_tampering() {
        for n in [1, 3, 8, 17, 127] {
            let prover = LinearInnerProductProverVerifier::new(b"compact-test", n);
            let witness = LinearInnerProductProofWitness {
                a: (1..=n).map(|value| Scalar::from(value as u64)).collect(),
                delta_a: Scalar::from(42u64),
            };
            let statement = LinearInnerProductProofStatement {
                n,
                b: vec![Scalar::ONE; n],
                c: witness.a.iter().sum(),
                comm_a: prover.commit(&witness.a, witness.delta_a).unwrap(),
            };
            let proof =
                prover.prove(&statement, &witness, &mut MerlinTranscript::new(b"session")).unwrap();
            prover.verify(&statement, &proof, &mut MerlinTranscript::new(b"session")).unwrap();
            assert!(prover
                .verify(&statement, &proof, &mut MerlinTranscript::new(b"other-session"))
                .is_err());
            let LinearInnerProductProof::Compact(mut compact) = proof else {
                panic!("Expected compact proof")
            };
            assert_eq!(
                compact.to_bytes().len(),
                64 * n.next_power_of_two().trailing_zeros() as usize + 96
            );
            let restored = CompactInnerProductProof::from_bytes(&compact.to_bytes()).unwrap();
            prover
                .verify(
                    &statement,
                    &LinearInnerProductProof::Compact(restored),
                    &mut MerlinTranscript::new(b"session"),
                )
                .unwrap();
            compact.response += Scalar::ONE;
            assert!(prover
                .verify(
                    &statement,
                    &LinearInnerProductProof::Compact(compact),
                    &mut MerlinTranscript::new(b"session")
                )
                .is_err());
            let legacy = prover
                .prove_linear(&statement, &witness, &mut MerlinTranscript::new(b"session"))
                .unwrap();
            prover.verify(&statement, &legacy, &mut MerlinTranscript::new(b"session")).unwrap();
        }
    }

    #[test]
    fn batch_isolates_invalid_contributions_with_mixed_proof_versions() {
        let prover = LinearInnerProductProverVerifier::new(b"batch-test", 3);
        let witness = LinearInnerProductProofWitness {
            a: vec![Scalar::ONE; 3],
            delta_a: Scalar::from(42u64),
        };
        let statement = LinearInnerProductProofStatement {
            n: 3,
            b: vec![Scalar::ONE; 3],
            c: Scalar::from(3u64),
            comm_a: prover.commit(&witness.a, witness.delta_a).unwrap(),
        };
        let mut groups = Vec::new();
        for index in 0..12 {
            let mut transcript = MerlinTranscript::new(b"batch");
            let mut proof = if index % 2 == 0 {
                prover.prove(&statement, &witness, &mut transcript).unwrap()
            } else {
                prover.prove_linear(&statement, &witness, &mut transcript).unwrap()
            };
            if index == 3 || index == 8 {
                match &mut proof {
                    LinearInnerProductProof::Linear(proof) => proof.delta_ += Scalar::ONE,
                    LinearInnerProductProof::Compact(proof) => {
                        proof.blinding_response += Scalar::ONE
                    }
                }
            }
            groups.push(vec![prover
                .prepare_verification(&statement, &proof, &mut MerlinTranscript::new(b"batch"))
                .unwrap()]);
        }
        let expected: Vec<_> =
            groups.iter().map(|group| prover.verify_equation(&group[0]).is_ok()).collect();
        assert_eq!(expected, (0..12).map(|index| index != 3 && index != 8).collect::<Vec<_>>());
        assert_eq!(prover.verify_batch(&groups), expected);
        assert_eq!(prover.verify_batch(&groups[..3]), vec![true; 3]);
    }

    #[test]
    fn batch_does_not_cancel_invalid_equations_within_one_contribution() {
        let prover = LinearInnerProductProverVerifier::new(b"cancellation-test", 3);
        let witness = LinearInnerProductProofWitness {
            a: vec![Scalar::ONE; 3],
            delta_a: Scalar::from(42u64),
        };
        let statement = LinearInnerProductProofStatement {
            n: 3,
            b: vec![Scalar::ONE; 3],
            c: Scalar::from(3u64),
            comm_a: prover.commit(&witness.a, witness.delta_a).unwrap(),
        };
        let proof = prover
            .prove_compact(&statement, &witness, &mut MerlinTranscript::new(b"batch"))
            .unwrap();
        let mut plus = proof.clone();
        let mut minus = proof.clone();
        plus.blinding_response += Scalar::ONE;
        minus.blinding_response -= Scalar::ONE;
        let prepare = |proof| {
            prover
                .prepare_verification(
                    &statement,
                    &LinearInnerProductProof::Compact(proof),
                    &mut MerlinTranscript::new(b"batch"),
                )
                .unwrap()
        };
        let groups = vec![vec![prepare(plus), prepare(minus)], vec![prepare(proof)]];
        assert_eq!(prover.verify_batch(&groups), vec![false, true]);
    }

    #[gtest]
    fn test_valid_linear_zk_inner_product_proof() -> googletest::Result<()> {
        let a: Vec<Scalar> = (1..5).map(|x| Scalar::from(x as u64)).collect();
        let mut rng = rand::thread_rng();

        let prover = LinearInnerProductProverVerifier::new(b"42", a.len());
        let delta_a = Scalar::random(&mut rng);
        let comm_a = prover.commit(&a, delta_a)?;
        let b: Vec<Scalar> = (5..9).map(|x| Scalar::from(x as u64)).collect();
        let c: Scalar = Scalar::from(5 + 12 + 21 + 32 as u64);
        let mut transcript = MerlinTranscript::new(b"linear_ip_zkp_test");

        let verifier = LinearInnerProductProverVerifier::new(b"42", a.len());
        verify_eq!(prover.params.F, verifier.params.F)?;
        verify_eq!(prover.params.F_, verifier.params.F_)?;
        verify_eq!(prover.params.G, verifier.params.G)?;
        let statement = LinearInnerProductProofStatement { n: a.len(), b: b, c: c, comm_a: comm_a };
        let proof = prover.prove(
            &statement,
            &LinearInnerProductProofWitness { a: a, delta_a: delta_a },
            &mut transcript,
        )?;

        let mut transcript = MerlinTranscript::new(b"linear_ip_zkp_test");
        verifier.verify(&statement, &proof, &mut transcript)?;
        Ok(())
    }

    #[gtest]
    fn test_invalid_linear_zk_inner_product_proof() -> googletest::Result<()> {
        let a: Vec<Scalar> = (1..5).map(|x| Scalar::from(x as u64)).collect();
        let mut rng = rand::thread_rng();
        let mut transcript = MerlinTranscript::new(b"linear_ip_zkp_test");

        let prover = LinearInnerProductProverVerifier::new(b"42", a.len());
        let delta_a = Scalar::random(&mut rng);
        let comm_a = prover.commit(&a, delta_a)?;
        let b: Vec<Scalar> = (5..9).map(|x| Scalar::from(x as u64)).collect();

        // Proof is invalid, since c = <a, b> + 1.
        let c: Scalar = Scalar::from(5 + 12 + 21 + 32 + 1 as u64);

        let verifier = LinearInnerProductProverVerifier::new(b"42", a.len());
        let statement = LinearInnerProductProofStatement { n: a.len(), b: b, c: c, comm_a: comm_a };
        let proof = prover.prove(
            &statement,
            &LinearInnerProductProofWitness { a: a, delta_a: delta_a },
            &mut transcript,
        )?;

        let mut transcript = MerlinTranscript::new(b"linear_ip_zkp_test");
        verify_that!(
            verifier.verify(&statement, &proof, &mut transcript),
            status_is(status::StatusErrorCode::PERMISSION_DENIED)
        )
    }
}
