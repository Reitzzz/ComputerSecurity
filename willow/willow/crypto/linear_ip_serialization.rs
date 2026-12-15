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

use curve25519_dalek::ristretto::CompressedRistretto;
use curve25519_dalek::Scalar;
use proofs_rust_proto::LinearInnerProductProofProto;
use protobuf::{proto, AsView};
use zk_linear_innerproduct::LinearInnerProductProof;

#[allow(non_snake_case)]
pub fn linear_inner_product_proof_to_proto(
    proof: &LinearInnerProductProof,
) -> LinearInnerProductProofProto {
    let mut a_packed = Vec::with_capacity(32 * proof.a_.len());
    for scalar in &proof.a_ {
        a_packed.extend_from_slice(scalar.as_bytes());
    }
    proto!(LinearInnerProductProofProto {
        version: 2,
        a_packed: a_packed,
        delta: proof.delta_.as_bytes().as_slice(),
        c: proof.c_.as_bytes().as_slice(),
        r: proof.R.as_bytes().as_slice(),
    })
}

#[allow(non_snake_case)]
pub fn linear_inner_product_proof_from_proto(
    proto: impl AsView<Proxied = LinearInnerProductProofProto>,
) -> Result<LinearInnerProductProof, status::StatusError> {
    let proto = proto.as_view();
    if !proto.compact_proof().is_empty() {
        return Err(status::invalid_argument("Unsupported compact proof encoding"));
    }
    let a_ = match proto.version() {
        0 if proto.a_packed().is_empty() => proto
            .a()
            .iter()
            .map(|bytes| {
                let array: [u8; 32] = bytes
                    .try_into()
                    .map_err(|_| status::invalid_argument("a_ element has incorrect length"))?;
                Ok(Scalar::from_bytes_mod_order(array))
            })
            .collect::<Result<Vec<_>, status::StatusError>>()?,
        2 if proto.a().is_empty() && proto.a_packed().len() % 32 == 0 => {
            let mut responses = Vec::with_capacity(proto.a_packed().len() / 32);
            for bytes in proto.a_packed().chunks_exact(32) {
                responses.push(
                    Option::<Scalar>::from(Scalar::from_canonical_bytes(bytes.try_into().unwrap()))
                        .ok_or_else(|| {
                            status::invalid_argument("a_ contains a noncanonical scalar")
                        })?,
                );
            }
            responses
        }
        _ => return Err(status::invalid_argument("Unsupported or mixed linear proof encoding")),
    };

    let decode_scalar = |bytes: &[u8]| -> Result<Scalar, status::StatusError> {
        let array: [u8; 32] = bytes
            .try_into()
            .map_err(|_| status::invalid_argument("Linear proof scalar has incorrect length"))?;
        if proto.version() == 0 {
            Ok(Scalar::from_bytes_mod_order(array))
        } else {
            Option::<Scalar>::from(Scalar::from_canonical_bytes(array))
                .ok_or_else(|| status::invalid_argument("Noncanonical linear proof scalar"))
        }
    };
    let delta_ = decode_scalar(proto.delta())?;
    let c_ = decode_scalar(proto.c())?;

    let R = CompressedRistretto(
        proto.r().try_into().map_err(|_| status::invalid_argument("R has incorrect length"))?,
    );

    Ok(LinearInnerProductProof { a_, delta_, c_, R })
}

#[cfg(test)]
mod tests {
    use super::*;
    use curve25519_dalek::scalar::Scalar;
    use googletest::gtest;
    use merlin::Transcript as MerlinTranscript;
    use protobuf::{Parse, Serialize};
    use rand;
    use zk_linear_innerproduct::LinearInnerProductProverVerifier;
    use zk_traits::{
        LinearInnerProductProofStatement, LinearInnerProductProofWitness, ZeroKnowledgeProver,
        ZeroKnowledgeVerifier,
    };

    #[gtest]
    #[allow(non_snake_case)]
    fn test_proof_proto_roundtrip() -> googletest::Result<()> {
        let a: Vec<Scalar> = (1..5).map(|x| Scalar::from(x as u64)).collect();
        let mut rng = rand::thread_rng();

        let prover = LinearInnerProductProverVerifier::new(b"42", a.len());
        let delta_a = Scalar::random(&mut rng);
        let comm_a = prover.commit(&a, delta_a)?;
        let b: Vec<Scalar> = (5..9).map(|x| Scalar::from(x as u64)).collect();
        let c: Scalar = Scalar::from(5 + 12 + 21 + 32 as u64);
        let mut transcript = MerlinTranscript::new(b"linear_ip_zkp_test");

        let verifier = LinearInnerProductProverVerifier::new(b"42", a.len());
        let statement = LinearInnerProductProofStatement { n: a.len(), b: b, c: c, comm_a: comm_a };
        let proof = prover.prove(
            &statement,
            &LinearInnerProductProofWitness { a: a, delta_a: delta_a },
            &mut transcript,
        )?;

        let dense = linear_inner_product_proof_to_proto(&proof);
        assert_eq!(dense.version(), 2);
        assert!(dense.a().is_empty());
        assert_eq!(dense.a_packed().len(), 32 * proof.a_.len());
        let legacy = proto!(LinearInnerProductProofProto {
            a: proof.a_.iter().map(|s| s.as_bytes().as_slice()),
            delta: proof.delta_.as_bytes().as_slice(),
            c: proof.c_.as_bytes().as_slice(),
            r: proof.R.as_bytes().as_slice(),
        });
        for proto in [dense, legacy] {
            let wire = proto.serialize()?;
            let parsed = LinearInnerProductProofProto::parse(&wire)?;
            let decoded = linear_inner_product_proof_from_proto(parsed)?;
            assert_eq!(decoded.a_, proof.a_);
            assert_eq!(decoded.delta_, proof.delta_);
            assert_eq!(decoded.c_, proof.c_);
            assert_eq!(decoded.R, proof.R);
            let mut transcript = MerlinTranscript::new(b"linear_ip_zkp_test");
            verifier.verify(&statement, &decoded, &mut transcript)?;
        }
        Ok(())
    }

    #[test]
    fn rejects_mixed_unknown_truncated_and_noncanonical_vectors() {
        let scalar = Scalar::ONE.to_bytes();
        for (version, legacy, packed) in [
            (0, vec![], scalar.to_vec()),
            (2, vec![scalar.to_vec()], scalar.to_vec()),
            (1, vec![], vec![]),
            (3, vec![], vec![]),
            (2, vec![], vec![0; 31]),
            (2, vec![], vec![0xff; 32]),
            (0, vec![vec![0; 31]], vec![]),
        ] {
            let proto = proto!(LinearInnerProductProofProto {
                version: version,
                a: legacy.into_iter(),
                a_packed: packed,
                delta: scalar.as_slice(),
                c: scalar.as_slice(),
                r: scalar.as_slice(),
            });
            assert!(linear_inner_product_proof_from_proto(proto).is_err());
        }
        let legacy = proto!(LinearInnerProductProofProto {
            a: [vec![0xff; 32]],
            delta: scalar.as_slice(),
            c: scalar.as_slice(),
            r: scalar.as_slice(),
        });
        assert_eq!(
            linear_inner_product_proof_from_proto(legacy).unwrap().a_,
            vec![Scalar::from_bytes_mod_order([0xff; 32])]
        );
        for version in [0, 2] {
            for field in ["delta", "c", "compact_proof"] {
                let mut proto = proto!(LinearInnerProductProofProto {
                    version: version,
                    delta: scalar.as_slice(),
                    c: scalar.as_slice(),
                    r: scalar.as_slice(),
                });
                match field {
                    "delta" => proto.set_delta(vec![0xff; 32]),
                    "c" => proto.set_c(vec![0xff; 32]),
                    _ => proto.set_compact_proof(vec![1]),
                }
                assert_eq!(
                    linear_inner_product_proof_from_proto(proto).is_ok(),
                    version == 0 && field != "compact_proof"
                );
            }
        }
    }
}
