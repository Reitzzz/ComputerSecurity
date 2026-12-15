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
use curve25519_dalek::traits::{IsIdentity, VartimeMultiscalarMul};
use rand::Rng;
use std::iter;
use zk_traits::{
    LinearInnerProductProofStatement, LinearInnerProductProofWitness, Transcript,
    ZeroKnowledgeProver, ZeroKnowledgeVerifier,
};

// Inner product proof for <a,b> = c, with public b,c with O(|a|) proof size.
#[derive(Clone)]
#[allow(non_snake_case)]
pub struct LinearInnerProductProof {
    pub a_: Vec<Scalar>,
    pub delta_: Scalar,
    pub c_: Scalar,
    pub R: CompressedRistretto,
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
        G: (0..length)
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
        if a.len() != self.params.G.len() {
            return Err(status::permission_denied(
                "Length of a doesnt match length specified at prover construction.",
            ));
        }
        let C = RistrettoPoint::vartime_multiscalar_mul(
            a.iter().chain(iter::once(&randomness)),
            self.params.G.iter().chain(iter::once(&self.params.F_)),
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
        if end > self.params.G.len() {
            return Err(status::permission_denied(
                "End of range is beyond the size speicified at prover construction.",
            ));
        }
        if (end - start) != a.len() {
            return Err(status::permission_denied(
                "Length of a doesnt match the length of the specified range of generators.",
            ));
        }
        // Canonical scalars with bit 252 set are close to the scalar modulus.
        // Moving their sign to the point gives small negative witnesses short
        // scalars, so the existing variable-time MSM skips their leading zeros.
        let C = RistrettoPoint::vartime_multiscalar_mul(
            a.iter()
                .map(|scalar| if scalar.as_bytes()[31] == 0x10 { -scalar } else { *scalar })
                .chain(iter::once(randomness)),
            self.params.G[start..end]
                .iter()
                .zip(a)
                .map(|(point, scalar)| if scalar.as_bytes()[31] == 0x10 { -point } else { *point })
                .chain(iter::once(self.params.F_)),
        );
        Ok(C)
    }
}

impl
    ZeroKnowledgeProver<
        LinearInnerProductProofStatement<Scalar>,
        LinearInnerProductProofWitness<Scalar>,
    > for LinearInnerProductProverVerifier
{
    type Proof = LinearInnerProductProof;

    #[allow(non_snake_case)]
    fn prove(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        witness: &LinearInnerProductProofWitness<Scalar>,
        transcript: &mut impl Transcript,
    ) -> Result<Self::Proof, status::StatusError> {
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
        let c_ = inner_product(&r, &statement.b);
        let R = RistrettoPoint::vartime_multiscalar_mul(
            r.iter().chain([&delta_r, &c_]),
            self.params.G.iter().chain([&self.params.F_, &self.params.F]),
        )
        .compress();

        transcript.append_message(b"R", R.as_bytes());

        let mut buf = [0u8; 64];
        transcript.challenge_bytes(b"x", &mut buf);
        let x = Scalar::from_bytes_mod_order_wide(&buf);
        let a_ =
            witness.a.iter().zip(r.iter().map(|ri| ri * x)).map(|(ai, rix)| ai + rix).collect();
        let delta_ = witness.delta_a + delta_r * x;
        Ok(LinearInnerProductProof { a_: a_, delta_: delta_, c_: c_, R })
    }
}

pub struct VerificationEquation<'a> {
    responses: &'a [Scalar],
    value_response: Scalar,
    blinding_response: Scalar,
    challenge: Scalar,
    mask_commitment: RistrettoPoint,
    witness_commitment: RistrettoPoint,
}

impl LinearInnerProductProverVerifier {
    #[allow(non_snake_case)]
    pub fn prepare_verification<'a>(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        proof: &'a LinearInnerProductProof,
        transcript: &mut impl Transcript,
    ) -> Result<VerificationEquation<'a>, status::StatusError> {
        if self.params.G.len() != statement.n {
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
        Ok(VerificationEquation {
            responses: &proof.a_,
            value_response: inner_product(&proof.a_, &statement.b),
            blinding_response: proof.delta_,
            challenge: x,
            mask_commitment: R,
            witness_commitment: C,
        })
    }

    pub fn verify_equation(&self, equation: &VerificationEquation<'_>) -> status::Status {
        let expected = RistrettoPoint::vartime_multiscalar_mul(
            equation.responses.iter().chain([
                &equation.value_response,
                &equation.blinding_response,
                &(-equation.challenge),
            ]),
            self.params.G.iter().chain([
                &self.params.F,
                &self.params.F_,
                &equation.mask_commitment,
            ]),
        );
        if equation.witness_commitment != expected {
            return Err(status::permission_denied("Proof verification failed at final check"));
        }
        Ok(())
    }

    pub fn verify_batch(&self, groups: &[Vec<VerificationEquation<'_>>]) -> Vec<bool> {
        // Small batches avoid the fixed cost of a failed combined check.
        if groups.len() <= 8 {
            return groups
                .iter()
                .map(|group| group.iter().all(|eq| self.verify_equation(eq).is_ok()))
                .collect();
        }
        if self.verify_combined(groups) {
            return vec![true; groups.len()];
        }
        if groups.len() > 16 {
            let mut rng = rand::thread_rng();
            let first = rng.gen_range(0..groups.len());
            let second = (first + rng.gen_range(1..groups.len())) % groups.len();
            let mut checked = Vec::with_capacity(2);
            for index in [first, second] {
                let valid = groups[index].iter().all(|eq| self.verify_equation(eq).is_ok());
                checked.push((index, valid));
                if !valid {
                    // Sampling only chooses the fallback strategy. Every accepted
                    // contribution still passes an individual or combined check.
                    return groups
                        .iter()
                        .enumerate()
                        .map(|(index, group)| {
                            checked.iter().find(|(i, _)| *i == index).map_or_else(
                                || group.iter().all(|eq| self.verify_equation(eq).is_ok()),
                                |(_, valid)| *valid,
                            )
                        })
                        .collect();
                }
            }
        }
        self.isolate_failed_batch(groups)
    }

    fn verify_combined(&self, groups: &[Vec<VerificationEquation<'_>>]) -> bool {
        let mut responses = vec![Scalar::ZERO; self.params.n];
        let mut value = Scalar::ZERO;
        let mut blinding = Scalar::ZERO;
        let equations = groups.iter().map(Vec::len).sum::<usize>();
        let mut scalars = Vec::with_capacity(2 * equations);
        let mut points = Vec::with_capacity(2 * equations);
        let mut rng = rand::thread_rng();
        for equation in groups.iter().flatten() {
            // Fresh full-field weights also cover the additional isolation checks.
            let mut weight = Scalar::random(&mut rng);
            while weight == Scalar::ZERO {
                weight = Scalar::random(&mut rng);
            }
            for (sum, response) in responses.iter_mut().zip(equation.responses) {
                *sum += weight * response;
            }
            value += weight * equation.value_response;
            blinding += weight * equation.blinding_response;
            scalars.extend([-weight * equation.challenge, -weight]);
            points.extend([equation.mask_commitment, equation.witness_commitment]);
        }
        RistrettoPoint::vartime_multiscalar_mul(
            responses.iter().chain([&value, &blinding]).chain(&scalars),
            self.params.G.iter().chain([&self.params.F, &self.params.F_]).chain(&points),
        )
        .is_identity()
    }

    fn isolate_failed_batch(&self, groups: &[Vec<VerificationEquation<'_>>]) -> Vec<bool> {
        if groups.len() <= 16 {
            return groups
                .iter()
                .map(|group| group.iter().all(|eq| self.verify_equation(eq).is_ok()))
                .collect();
        }
        let (left, right) = groups.split_at(groups.len() / 2);
        let left_valid = self.verify_combined(left);
        let right_valid = self.verify_combined(right);
        // Recurse only when one half is already valid. Dense invalid inputs stop
        // after two failed child checks instead of expanding a verification tree.
        match (left_valid, right_valid) {
            (true, true) => vec![true; groups.len()],
            (false, false) => groups
                .iter()
                .map(|group| group.iter().all(|eq| self.verify_equation(eq).is_ok()))
                .collect(),
            (true, false) => {
                let mut accepted = vec![true; left.len()];
                accepted.extend(self.isolate_failed_batch(right));
                accepted
            }
            (false, true) => {
                let mut accepted = self.isolate_failed_batch(left);
                accepted.resize(groups.len(), true);
                accepted
            }
        }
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

    #[test]
    fn partial_commitment_matches_msm_for_short_and_full_width_scalars() {
        let prover = LinearInnerProductProverVerifier::new(b"signed-commitment", 1027);
        let mut rng = rand::thread_rng();
        let values = [
            Scalar::ZERO,
            Scalar::ONE,
            -Scalar::ONE,
            Scalar::from(1u128 << 120),
            -Scalar::from(1u128 << 120),
            Scalar::from(u128::MAX),
            -Scalar::from(u128::MAX),
            Scalar::random(&mut rng),
        ];
        let scalars: Vec<_> = values.into_iter().cycle().take(1024).collect();
        let randomness = Scalar::random(&mut rng);
        for len in [0, 127, 128, 499, 500, 799, 800, 1024] {
            let expected = RistrettoPoint::vartime_multiscalar_mul(
                scalars[..len].iter().chain(iter::once(&randomness)),
                prover.params.G[3..3 + len].iter().chain(iter::once(&prover.params.F_)),
            );
            assert_eq!(
                prover.commit_partial(&scalars[..len], randomness, 3, 3 + len).unwrap(),
                expected,
            );
        }
    }

    #[test]
    fn batch_borrows_responses_and_isolates_invalid_relations() {
        let prover = LinearInnerProductProverVerifier::new(b"batch-test", 17);
        let witness = LinearInnerProductProofWitness {
            a: vec![Scalar::from(3u64); 17],
            delta_a: Scalar::from(9u64),
        };
        let statement = LinearInnerProductProofStatement {
            n: 17,
            b: vec![Scalar::ONE; 17],
            c: Scalar::from(51u64),
            comm_a: prover.commit(&witness.a, witness.delta_a).unwrap(),
        };
        let proof =
            prover.prove(&statement, &witness, &mut MerlinTranscript::new(b"batch")).unwrap();
        let mut groups = Vec::new();
        for index in 0..9 {
            let mut equation = prover
                .prepare_verification(&statement, &proof, &mut MerlinTranscript::new(b"batch"))
                .unwrap();
            assert!(std::ptr::eq(equation.responses, proof.a_.as_slice()));
            if index == 2 || index == 7 {
                equation.blinding_response += Scalar::ONE;
            }
            groups.push(vec![equation]);
        }
        assert_eq!(
            prover.verify_batch(&groups),
            vec![true, true, false, true, true, true, true, false, true]
        );
        let mut positive = prover
            .prepare_verification(&statement, &proof, &mut MerlinTranscript::new(b"batch"))
            .unwrap();
        let mut negative = prover
            .prepare_verification(&statement, &proof, &mut MerlinTranscript::new(b"batch"))
            .unwrap();
        positive.blinding_response += Scalar::ONE;
        negative.blinding_response -= Scalar::ONE;
        let mut cancelling = vec![vec![positive, negative]];
        for _ in 0..8 {
            let good = prover
                .prepare_verification(&statement, &proof, &mut MerlinTranscript::new(b"batch"))
                .unwrap();
            cancelling.push(vec![good]);
        }
        let mut expected = vec![true; 9];
        expected[0] = false;
        assert_eq!(prover.verify_batch(&cancelling), expected);
        assert!(prover.verify_batch(&[]).is_empty());
    }

    #[test]
    fn batch_isolation_handles_sparse_dense_and_distributed_failures() {
        let prover = LinearInnerProductProverVerifier::new(b"isolation-test", 17);
        let witness = LinearInnerProductProofWitness {
            a: vec![Scalar::from(3u64); 17],
            delta_a: Scalar::from(9u64),
        };
        let statement = LinearInnerProductProofStatement {
            n: 17,
            b: vec![Scalar::ONE; 17],
            c: Scalar::from(51u64),
            comm_a: prover.commit(&witness.a, witness.delta_a).unwrap(),
        };
        let proof =
            prover.prove(&statement, &witness, &mut MerlinTranscript::new(b"isolation")).unwrap();
        for count in [16, 17, 32, 64] {
            let failures = [
                vec![],
                vec![0],
                vec![count - 1],
                (0..count / 2).collect(),
                (0..count).step_by(2).collect(),
                (0..count).collect(),
            ];
            for invalid in failures {
                let groups: Vec<_> = (0..count)
                    .map(|index| {
                        let mut equation = prover
                            .prepare_verification(
                                &statement,
                                &proof,
                                &mut MerlinTranscript::new(b"isolation"),
                            )
                            .unwrap();
                        if invalid.contains(&index) {
                            equation.blinding_response += Scalar::ONE;
                        }
                        vec![equation]
                    })
                    .collect();
                let expected: Vec<_> = (0..count).map(|i| !invalid.contains(&i)).collect();
                assert_eq!(prover.verify_batch(&groups), expected);
                if !invalid.is_empty() {
                    assert_eq!(prover.isolate_failed_batch(&groups), expected);
                }
            }
        }
    }
    use status_matchers_rs::status_is;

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
