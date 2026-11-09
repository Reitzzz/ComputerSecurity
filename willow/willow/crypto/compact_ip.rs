// Adapted from Dalek Bulletproofs linear_proof.rs, commit
// be67b6d5f5ad1c1f54d5511b52e6d645a1313d07. See compact_ip_LICENSE.txt.
// The folding equations implement GHL'21, Appendix E.3.

use super::*;
use curve25519_dalek::traits::MultiscalarMul;

#[derive(Clone)]
pub struct CompactInnerProductProof {
    pub left: Vec<CompressedRistretto>,
    pub right: Vec<CompressedRistretto>,
    pub commitment: CompressedRistretto,
    pub response: Scalar,
    pub blinding_response: Scalar,
}

impl CompactInnerProductProof {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(64 * self.left.len() + 96);
        for (left, right) in self.left.iter().zip(&self.right) {
            bytes.extend_from_slice(left.as_bytes());
            bytes.extend_from_slice(right.as_bytes());
        }
        bytes.extend_from_slice(self.commitment.as_bytes());
        bytes.extend_from_slice(self.response.as_bytes());
        bytes.extend_from_slice(self.blinding_response.as_bytes());
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, status::StatusError> {
        if bytes.len() < 96 || (bytes.len() - 96) % 64 != 0 || bytes.len() > 64 * 31 + 96 {
            return Err(status::invalid_argument("Invalid compact proof encoding length"));
        }
        let rounds = (bytes.len() - 96) / 64;
        let elements: Vec<[u8; 32]> =
            bytes.chunks_exact(32).map(|chunk| chunk.try_into().unwrap()).collect();
        let response =
            Option::<Scalar>::from(Scalar::from_canonical_bytes(elements[2 * rounds + 1]))
                .ok_or_else(|| status::invalid_argument("Noncanonical compact response"))?;
        let blinding_response =
            Option::<Scalar>::from(Scalar::from_canonical_bytes(elements[2 * rounds + 2]))
                .ok_or_else(|| {
                    status::invalid_argument("Noncanonical compact blinding response")
                })?;
        Ok(Self {
            left: (0..rounds).map(|i| CompressedRistretto(elements[2 * i])).collect(),
            right: (0..rounds).map(|i| CompressedRistretto(elements[2 * i + 1])).collect(),
            commitment: CompressedRistretto(elements[2 * rounds]),
            response,
            blinding_response,
        })
    }
}

fn challenge(transcript: &mut impl Transcript, label: &'static [u8]) -> Scalar {
    let mut bytes = [0; 64];
    transcript.challenge_bytes(label, &mut bytes);
    Scalar::from_bytes_mod_order_wide(&bytes)
}

impl LinearInnerProductProverVerifier {
    fn compact_statement(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        transcript: &mut impl Transcript,
    ) -> Result<RistrettoPoint, status::StatusError> {
        if statement.n == 0 || statement.n != self.params.n || statement.b.len() != statement.n {
            return Err(status::invalid_argument("Invalid compact inner product dimension"));
        }
        let commitment = statement
            .comm_a
            .decompress()
            .ok_or_else(|| status::permission_denied("Invalid witness commitment"))?
            + self.params.F * statement.c;
        transcript.append_message(b"dom-sep", b"WillowCompactLinearInnerProduct-v1");
        append_params_to_transcript(transcript, &self.params);
        for value in &statement.b {
            transcript.append_message(b"b_i", value.as_bytes());
        }
        transcript.append_message(b"C", commitment.compress().as_bytes());
        Ok(commitment)
    }

    pub fn prove_compact(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        witness: &LinearInnerProductProofWitness<Scalar>,
        transcript: &mut impl Transcript,
    ) -> Result<CompactInnerProductProof, status::StatusError> {
        self.compact_statement(statement, transcript)?;
        if witness.a.len() != statement.n {
            return Err(status::invalid_argument("Invalid compact witness dimension"));
        }
        let mut secret = witness.a.clone();
        let mut public = statement.b.clone();
        let mut generators = self.params.G.clone();
        secret.resize(generators.len(), Scalar::ZERO);
        public.resize(generators.len(), Scalar::ZERO);
        let mut blinding = witness.delta_a;
        let mut rng = rand::thread_rng();
        let mut left = Vec::new();
        let mut right = Vec::new();
        while secret.len() > 1 {
            let half = secret.len() / 2;
            let left_blinding = Scalar::random(&mut rng);
            let right_blinding = Scalar::random(&mut rng);
            // Witness-dependent multiscalar multiplication must be constant-time.
            let left_point = RistrettoPoint::multiscalar_mul(
                secret[..half]
                    .iter()
                    .chain([&left_blinding, &inner_product(&secret[..half], &public[half..])]),
                generators[half..].iter().chain([&self.params.F_, &self.params.F]),
            )
            .compress();
            let right_point = RistrettoPoint::multiscalar_mul(
                secret[half..]
                    .iter()
                    .chain([&right_blinding, &inner_product(&secret[half..], &public[..half])]),
                generators[..half].iter().chain([&self.params.F_, &self.params.F]),
            )
            .compress();
            transcript.append_message(b"L", left_point.as_bytes());
            transcript.append_message(b"R", right_point.as_bytes());
            let x = challenge(transcript, b"x_j");
            let inverse = x.invert();
            for i in 0..half {
                secret[i] = secret[i] + inverse * secret[half + i];
                public[i] = public[i] + x * public[half + i];
                generators[i] = generators[i] + x * generators[half + i];
            }
            secret.truncate(half);
            public.truncate(half);
            generators.truncate(half);
            blinding += x * left_blinding + inverse * right_blinding;
            left.push(left_point);
            right.push(right_point);
        }
        let mask = Scalar::random(&mut rng);
        let blind_mask = Scalar::random(&mut rng);
        let commitment =
            (blind_mask * self.params.F_ + mask * public[0] * self.params.F + mask * generators[0])
                .compress();
        transcript.append_message(b"S", commitment.as_bytes());
        let x = challenge(transcript, b"x_star");
        Ok(CompactInnerProductProof {
            left,
            right,
            commitment,
            response: mask + x * secret[0],
            blinding_response: blind_mask + x * blinding,
        })
    }

    pub(super) fn prepare_compact(
        &self,
        statement: &LinearInnerProductProofStatement<Scalar>,
        proof: &CompactInnerProductProof,
        transcript: &mut impl Transcript,
    ) -> Result<VerificationEquation, status::StatusError> {
        let commitment = self.compact_statement(statement, transcript)?;
        let rounds = self.params.G.len().trailing_zeros() as usize;
        if proof.left.len() != rounds || proof.right.len() != rounds {
            return Err(status::permission_denied("Invalid compact proof length"));
        }
        let mut challenges = Vec::with_capacity(rounds);
        let mut inverses = Vec::with_capacity(rounds);
        let mut points = vec![commitment];
        for (left, right) in proof.left.iter().zip(&proof.right) {
            let left_point = left
                .decompress()
                .ok_or_else(|| status::permission_denied("Invalid compact proof point"))?;
            let right_point = right
                .decompress()
                .ok_or_else(|| status::permission_denied("Invalid compact proof point"))?;
            validate_and_append_point(transcript, b"L", left)?;
            validate_and_append_point(transcript, b"R", right)?;
            let x = challenge(transcript, b"x_j");
            challenges.push(x);
            inverses.push(x.invert());
            points.extend([left_point, right_point]);
        }
        points.push(
            proof
                .commitment
                .decompress()
                .ok_or_else(|| status::permission_denied("Invalid compact base commitment"))?,
        );
        transcript.append_message(b"S", proof.commitment.as_bytes());
        let final_challenge = challenge(transcript, b"x_star");
        let mut weights = vec![Scalar::ONE];
        for x in challenges.iter().rev() {
            let previous_len = weights.len();
            for i in 0..previous_len {
                weights.push(weights[i] * x);
            }
        }
        let public_base = inner_product(&weights[..statement.n], &statement.b);
        let mut scalars = vec![-final_challenge];
        for (x, inverse) in challenges.iter().zip(&inverses) {
            scalars.extend([-final_challenge * x, -final_challenge * inverse]);
        }
        scalars.push(-Scalar::ONE);
        Ok(VerificationEquation {
            generator_scalars: weights.into_iter().map(|weight| proof.response * weight).collect(),
            value_scalar: proof.response * public_base,
            blinding_scalar: proof.blinding_response,
            scalars,
            points,
        })
    }
}
