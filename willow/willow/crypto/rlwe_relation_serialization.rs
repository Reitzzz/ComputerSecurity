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
use linear_ip_serialization::{
    linear_inner_product_proof_from_proto, linear_inner_product_proof_to_proto,
};
use proofs_rust_proto::RlweRelationProofProto;
use protobuf::{proto, AsView};
use zk_rlwe_relation::RlweRelationProof;

pub fn rlwe_relation_proof_to_proto(proof: &RlweRelationProof) -> RlweRelationProofProto {
    proto!(RlweRelationProofProto {
        comm_rev: proof.comm_rev.as_bytes().as_slice(),
        comm_wrho: proof.comm_wrho.as_bytes().as_slice(),
        comm_y_r: proof.comm_y_r.as_bytes().as_slice(),
        comm_y_e: proof.comm_y_e.as_bytes().as_slice(),
        comm_y_vw: proof.comm_y_vw.as_bytes().as_slice(),
        version: 2,
        z_r_packed: pack_responses(&proof.z_r),
        z_e_packed: pack_responses(&proof.z_e),
        z_vw_packed: pack_responses(&proof.z_vw),
        lip_proof: linear_inner_product_proof_to_proto(&proof.lip_proof),
    })
}

fn response_width(magnitude: &[u8; 32]) -> usize {
    let last = magnitude.iter().rposition(|&byte| byte != 0).unwrap_or(0);
    (last * 8 + (8 - magnitude[last].leading_zeros()) as usize + 1).div_ceil(8)
}

fn pack_responses(responses: &[Scalar]) -> Vec<u8> {
    let mut width = 1;
    let centered: Vec<_> = responses
        .iter()
        .map(|scalar| {
            let positive = scalar.to_bytes();
            let negative = (-scalar).to_bytes();
            let sign = positive.iter().rev().cmp(negative.iter().rev()).is_gt();
            let magnitude = if sign { negative } else { positive };
            width = width.max(response_width(&magnitude));
            (sign, magnitude)
        })
        .collect();
    let mut bytes = Vec::with_capacity(1 + responses.len() * width);
    bytes.push(width as u8);
    for (sign, mut magnitude) in centered {
        magnitude[width - 1] |= (sign as u8) << 7;
        bytes.extend_from_slice(&magnitude[..width]);
    }
    bytes
}

fn unpack_responses(bytes: &[u8]) -> Result<Vec<Scalar>, status::StatusError> {
    let (&width, payload) = bytes
        .split_first()
        .ok_or_else(|| status::invalid_argument("Missing range response width"))?;
    let width = width as usize;
    if !(1..=32).contains(&width) || payload.len() % width != 0 {
        return Err(status::invalid_argument("Invalid packed range response length"));
    }
    let mut responses = Vec::with_capacity(payload.len() / width);
    let mut minimum_width = 1;
    for chunk in payload.chunks_exact(width) {
        let mut magnitude = [0u8; 32];
        magnitude[..width].copy_from_slice(chunk);
        let sign = magnitude[width - 1] & 0x80 != 0;
        magnitude[width - 1] &= 0x7f;
        let scalar = Option::<Scalar>::from(Scalar::from_canonical_bytes(magnitude))
            .ok_or_else(|| status::invalid_argument("Noncanonical range response magnitude"))?;
        let negative = -scalar;
        if magnitude.iter().rev().cmp(negative.as_bytes().iter().rev()).is_gt()
            || (sign && scalar == Scalar::ZERO)
        {
            return Err(status::invalid_argument("Noncentered range response magnitude"));
        }
        minimum_width = minimum_width.max(response_width(&magnitude));
        responses.push(if sign { negative } else { scalar });
    }
    if width != minimum_width {
        return Err(status::invalid_argument("Nonminimal range response width"));
    }
    Ok(responses)
}

fn legacy_responses<'a>(
    values: impl Iterator<Item = &'a [u8]>,
) -> Result<Vec<Scalar>, status::StatusError> {
    values
        .map(|bytes| {
            let array: [u8; 32] = bytes.try_into().map_err(|_| {
                status::invalid_argument("Range response element has incorrect length")
            })?;
            Ok(Scalar::from_bytes_mod_order(array))
        })
        .collect()
}

pub fn rlwe_relation_proof_from_proto(
    proto: impl AsView<Proxied = RlweRelationProofProto>,
) -> Result<RlweRelationProof, status::StatusError> {
    let proto = proto.as_view();
    if proto.version() != proto.lip_proof().version() {
        return Err(status::invalid_argument("Mixed range and linear proof versions"));
    }
    let comm_rev = CompressedRistretto(
        proto
            .comm_rev()
            .try_into()
            .map_err(|_| status::invalid_argument("comm_rev has incorrect length"))?,
    );
    let comm_wrho = CompressedRistretto(
        proto
            .comm_wrho()
            .try_into()
            .map_err(|_| status::invalid_argument("comm_wrho has incorrect length"))?,
    );
    let comm_y_r = CompressedRistretto(
        proto
            .comm_y_r()
            .try_into()
            .map_err(|_| status::invalid_argument("comm_y_r has incorrect length"))?,
    );
    let comm_y_e = CompressedRistretto(
        proto
            .comm_y_e()
            .try_into()
            .map_err(|_| status::invalid_argument("comm_y_e has incorrect length"))?,
    );
    let comm_y_vw = CompressedRistretto(
        proto
            .comm_y_vw()
            .try_into()
            .map_err(|_| status::invalid_argument("comm_y_vw has incorrect length"))?,
    );

    let (z_r, z_e, z_vw) = match proto.version() {
        0 if proto.z_r_packed().is_empty()
            && proto.z_e_packed().is_empty()
            && proto.z_vw_packed().is_empty() =>
        {
            (
                legacy_responses(proto.z_r().iter())?,
                legacy_responses(proto.z_e().iter())?,
                legacy_responses(proto.z_vw().iter())?,
            )
        }
        2 if proto.z_r().is_empty() && proto.z_e().is_empty() && proto.z_vw().is_empty() => {
            // Range challenges always have 128 responses, independent of ring dimension.
            for bytes in [proto.z_r_packed(), proto.z_e_packed(), proto.z_vw_packed()] {
                if bytes.first().is_none_or(|&width| bytes.len() != 1 + 128 * width as usize) {
                    return Err(status::invalid_argument(
                        "Packed range response count must be 128",
                    ));
                }
            }
            (
                unpack_responses(proto.z_r_packed())?,
                unpack_responses(proto.z_e_packed())?,
                unpack_responses(proto.z_vw_packed())?,
            )
        }
        _ => return Err(status::invalid_argument("Unsupported or mixed range proof encoding")),
    };

    let lip_proof = linear_inner_product_proof_from_proto(proto.lip_proof())?;

    Ok(RlweRelationProof {
        comm_rev,
        comm_wrho,
        comm_y_r,
        comm_y_e,
        comm_y_vw,
        z_r,
        z_e,
        z_vw,
        lip_proof,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ahe::{create_public_parameters, get_moduli, get_rns_context_ref};
    use googletest::gtest;
    use merlin::Transcript as MerlinTranscript;
    use protobuf::{Parse, Serialize};
    use shell_types::read_small_rns_polynomial_from_buffer;
    use single_thread_hkdf::generate_seed;
    use zk_rlwe_relation::RlweRelationProverVerifier;
    use zk_traits::{
        RlweRelationProofStatement, RlweRelationProofWitness, ZeroKnowledgeProver,
        ZeroKnowledgeVerifier,
    };

    #[gtest]
    fn test_proof_proto_roundtrip() -> googletest::Result<()> {
        // We create an ahe_parameters instance to get the context reference and moduli objects.
        let qvec = vec![1000_000_009];
        let seed_wrapper = generate_seed()?;
        let ahe_parameters = create_public_parameters(2, 54001, &qvec, 1, 1.0, 1.0, &seed_wrapper)?;
        let context = get_rns_context_ref(&ahe_parameters);
        let n = 4;
        let q = 1000_000_009;
        let moduli = get_moduli(&ahe_parameters);

        let a_buffer = [1, 2, 3, 4];
        let r_buffer = [1, 0, 1, -1];
        let e_buffer = [5, -9, 1, 12];
        let c_buffer = [5, -8, 9, 17];
        let v_buffer = [-1, -1, 4, 0];

        let a = read_small_rns_polynomial_from_buffer(&a_buffer, n as u64, &moduli)?;
        let c = read_small_rns_polynomial_from_buffer(&c_buffer, n as u64, &moduli)?;
        let r = read_small_rns_polynomial_from_buffer(&r_buffer, n as u64, &moduli)?;
        let e = read_small_rns_polynomial_from_buffer(&e_buffer, n as u64, &moduli)?;
        let v = read_small_rns_polynomial_from_buffer(&v_buffer, n as u64, &moduli)?;

        let statement = RlweRelationProofStatement {
            n: n,
            context: context,
            a: &a,
            flip_a: false,
            c: &c,
            q: q,
            bound_e: 16,
            bound_r: 1,
        };
        let witness = RlweRelationProofWitness { r: &r, e: &e, v: &v };
        let transcript_initializer = b"Rlwe Test Transcript";

        let prover = RlweRelationProverVerifier::new(b"42", statement.n);
        let mut transcript = MerlinTranscript::new(transcript_initializer);
        let proof = prover.prove(&statement, &witness, &mut transcript)?;

        let dense = rlwe_relation_proof_to_proto(&proof);
        assert_eq!(dense.version(), 2);
        assert!(dense.z_r().is_empty());
        let legacy = proto!(RlweRelationProofProto {
            comm_rev: proof.comm_rev.as_bytes().as_slice(),
            comm_wrho: proof.comm_wrho.as_bytes().as_slice(),
            comm_y_r: proof.comm_y_r.as_bytes().as_slice(),
            comm_y_e: proof.comm_y_e.as_bytes().as_slice(),
            comm_y_vw: proof.comm_y_vw.as_bytes().as_slice(),
            z_r: proof.z_r.iter().map(|s| s.as_bytes().as_slice()),
            z_e: proof.z_e.iter().map(|s| s.as_bytes().as_slice()),
            z_vw: proof.z_vw.iter().map(|s| s.as_bytes().as_slice()),
            lip_proof: proto!(proofs_rust_proto::LinearInnerProductProofProto {
                a: proof.lip_proof.a_.iter().map(|s| s.as_bytes().as_slice()),
                delta: proof.lip_proof.delta_.as_bytes().as_slice(),
                c: proof.lip_proof.c_.as_bytes().as_slice(),
                r: proof.lip_proof.R.as_bytes().as_slice(),
            }),
        });
        assert!(dense.serialize()?.len() < legacy.serialize()?.len());
        for (outer, inner) in [(&dense, &legacy), (&legacy, &dense)] {
            let mut mixed = RlweRelationProofProto::parse(&outer.serialize()?)?;
            mixed.set_lip_proof(inner.lip_proof());
            assert!(rlwe_relation_proof_from_proto(mixed).is_err());
        }
        let mut mixed_dense = RlweRelationProofProto::parse(&dense.serialize()?)?;
        mixed_dense.set_z_r(legacy.z_r().iter());
        assert!(rlwe_relation_proof_from_proto(mixed_dense).is_err());
        let mut mixed_legacy = RlweRelationProofProto::parse(&legacy.serialize()?)?;
        mixed_legacy.set_z_r_packed(dense.z_r_packed());
        assert!(rlwe_relation_proof_from_proto(mixed_legacy).is_err());
        let verifier = RlweRelationProverVerifier::new(b"42", statement.n);
        for proto in [dense, legacy] {
            let parsed = RlweRelationProofProto::parse(&proto.serialize()?)?;
            let decoded = rlwe_relation_proof_from_proto(parsed)?;
            assert_eq!(decoded.z_r, proof.z_r);
            assert_eq!(decoded.z_e, proof.z_e);
            assert_eq!(decoded.z_vw, proof.z_vw);
            assert_eq!(decoded.lip_proof.a_, proof.lip_proof.a_);
            let mut transcript = MerlinTranscript::new(transcript_initializer);
            verifier.verify(&statement, &decoded, &mut transcript)?;
        }
        for (version, legacy, packed) in [
            (0, vec![], vec![1]),
            (2, vec![vec![0; 32]], vec![1]),
            (1, vec![], vec![]),
            (3, vec![], vec![]),
            (2, vec![], vec![]),
            (2, vec![], vec![1; 1 + 128 + 1]),
            (2, vec![], vec![1; 1 + 1024 * 1024]),
        ] {
            let mut malformed = rlwe_relation_proof_to_proto(&proof);
            malformed.set_version(version);
            malformed.set_z_r(legacy.into_iter());
            malformed.set_z_r_packed(packed);
            assert!(rlwe_relation_proof_from_proto(malformed).is_err());
        }
        Ok(())
    }

    #[test]
    fn packed_responses_cover_signs_width_boundaries_and_full_scalar_domain() {
        assert_eq!(pack_responses(&[]), [1]);
        assert_eq!(pack_responses(&[Scalar::ZERO, Scalar::ONE, -Scalar::ONE]), [1, 0, 1, 0x81]);
        assert_eq!(
            pack_responses(&[Scalar::from(128u64), -Scalar::from(128u64)]),
            [2, 0x80, 0, 0x80, 0x80]
        );
        let mut values = vec![Scalar::ZERO];
        for bit in 0..252 {
            let mut bytes = [0u8; 32];
            bytes[bit / 8] = 1 << (bit % 8);
            let scalar = Scalar::from_bytes_mod_order(bytes);
            values.extend([
                scalar - Scalar::ONE,
                scalar,
                scalar + Scalar::ONE,
                -scalar + Scalar::ONE,
                -scalar,
                -scalar - Scalar::ONE,
            ]);
        }
        values.extend([
            Scalar::from_bytes_mod_order([0xff; 32]),
            Scalar::from(2u64).invert(),
            -Scalar::from(2u64).invert(),
        ]);
        for scalar in &values {
            assert_eq!(unpack_responses(&pack_responses(&[*scalar])).unwrap(), [*scalar]);
        }
        assert_eq!(unpack_responses(&pack_responses(&values)).unwrap(), values);
        assert_eq!(
            legacy_responses([&[0xff; 32][..]].into_iter()).unwrap(),
            [Scalar::from_bytes_mod_order([0xff; 32])]
        );
    }

    #[test]
    fn packed_responses_reject_invalid_lengths_and_noncanonical_values() {
        for bytes in [vec![], vec![0], vec![33], vec![2, 1], vec![1, 0x80], vec![2, 1, 0], vec![2]]
        {
            assert!(unpack_responses(&bytes).is_err(), "{bytes:?}");
        }
        let mut noncanonical = vec![32];
        noncanonical.extend([0xff; 32]);
        assert!(unpack_responses(&noncanonical).is_err());
        let mut noncentered = vec![32];
        noncentered.extend((-Scalar::ONE).to_bytes());
        assert!(unpack_responses(&noncentered).is_err());
        assert!(legacy_responses([&[0; 31][..]].into_iter()).is_err());
    }
}
