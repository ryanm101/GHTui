use anyhow::{Context, Result};
use jsonwebtoken::{encode, Algorithm, EncodingKey, Header};
use serde::{Deserialize, Serialize};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Serialize, Deserialize)]
struct Claims {
    iat: u64, // Issued at
    exp: u64, // Expiration
    iss: String, // Issuer (app_id)
}

/// Generate a JWT for GitHub App authentication
pub fn generate_jwt(app_id: u64, private_key_path: &str) -> Result<String> {
    // Read the private key from file
    let private_key_pem = fs::read_to_string(private_key_path)
        .with_context(|| format!("Failed to read private key from: {}", private_key_path))?;

    // Get current timestamp
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .context("Failed to get current time")?
        .as_secs();

    // JWT expires in 10 minutes (GitHub's maximum)
    let expiration = now + 600;

    let claims = Claims {
        iat: now,
        exp: expiration,
        iss: app_id.to_string(),
    };

    // Create encoding key from PEM
    let encoding_key = EncodingKey::from_rsa_pem(private_key_pem.as_bytes())
        .context("Failed to parse RSA private key")?;

    // Generate JWT with RS256 algorithm
    let header = Header::new(Algorithm::RS256);
    let token = encode(&header, &claims, &encoding_key)
        .context("Failed to encode JWT")?;

    Ok(token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_jwt_structure() {
        // This is just a structural test - actual JWT generation requires a valid key
        // In real usage, you'd test with a test key file
        let claims = Claims {
            iat: 1234567890,
            exp: 1234568490,
            iss: "12345".to_string(),
        };
        
        assert_eq!(claims.iss, "12345");
        assert_eq!(claims.exp - claims.iat, 600);
    }
}
