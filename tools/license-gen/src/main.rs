use chrono::Utc;
use ed25519_dalek::{Signer, SigningKey};
use rand_core::OsRng;
use serde_json::json;
use std::{env, fs, path::PathBuf};

fn main() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("keygen") => keygen(&args[1..]),
        Some("issue") => issue(&args[1..]),
        _ => Err(usage()),
    }
}

fn usage() -> String {
    "usage:\n  license-gen keygen --private <path>\n  license-gen issue --private <path> --now\n  license-gen issue --private <path> --order <order-id>".to_string()
}

fn flag_value(args: &[String], flag: &str) -> Result<String, String> {
    args.windows(2)
        .find(|pair| pair[0] == flag)
        .map(|pair| pair[1].clone())
        .ok_or_else(|| format!("missing {flag}"))
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|a| a == flag)
}

fn now_order_id() -> String {
    let now = Utc::now();
    format!("ORD-{}", now.format("%Y%m%d-%H%M%S"))
}

fn group_code(code: &str) -> String {
    let Some((prefix, rest)) = code.split_once('.') else {
        return code.to_string();
    };
    let Some((payload, signature)) = rest.split_once('.') else {
        return code.to_string();
    };
    format!(
        "{}.{}.{}",
        prefix,
        group_section(payload),
        group_section(signature)
    )
}

fn group_section(section: &str) -> String {
    section
        .as_bytes()
        .chunks(5)
        .map(|chunk| std::str::from_utf8(chunk).unwrap())
        .collect::<Vec<_>>()
        .join("-")
}

fn keygen(args: &[String]) -> Result<(), String> {
    let private_path = PathBuf::from(flag_value(args, "--private")?);
    if private_path.exists() {
        return Err(format!(
            "private key already exists: {}",
            private_path.display()
        ));
    }

    let signing_key = SigningKey::generate(&mut OsRng);
    let private_key = bs58::encode(signing_key.to_bytes()).into_string();
    let public_key = bs58::encode(signing_key.verifying_key().to_bytes()).into_string();

    fs::write(&private_path, private_key).map_err(|error| format!("write private key: {error}"))?;
    println!("public key: {public_key}");
    println!("write this public key to src-tauri/src/license/public_key.txt");
    Ok(())
}

fn issue(args: &[String]) -> Result<(), String> {
    let private_path = PathBuf::from(flag_value(args, "--private")?);
    let order = if has_flag(args, "--now") {
        now_order_id()
    } else {
        flag_value(args, "--order")?
    };
    let private_key_text =
        fs::read_to_string(&private_path).map_err(|error| format!("read private key: {error}"))?;
    let private_key_bytes = bs58::decode(private_key_text.trim())
        .into_vec()
        .map_err(|error| format!("decode private key: {error}"))?;
    let private_key_array: [u8; 32] = private_key_bytes
        .try_into()
        .map_err(|_| "private key must decode to 32 bytes".to_string())?;
    let signing_key = SigningKey::from_bytes(&private_key_array);

    let payload = json!({
        "p": "koru",
        "t": "pro",
        "o": order,
        "iat": Utc::now().date_naive().to_string(),
        "exp": serde_json::Value::Null,
    });
    let payload_bytes =
        serde_json::to_vec(&payload).map_err(|error| format!("encode payload: {error}"))?;
    let signature = signing_key.sign(&payload_bytes);
    let code = format!(
        "KORU1.{}.{}",
        bs58::encode(payload_bytes).into_string(),
        bs58::encode(signature.to_bytes()).into_string()
    );

    println!("{}", group_code(&code));
    Ok(())
}
