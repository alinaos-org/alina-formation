//! Alerts through the push service of the phone's own browser. The text is
//! encrypted for that browser (RFC 8291), so the service in between learns
//! when an alert was sent and its size, and nothing it says.
use crate::{
    Res,
    store::{self, Push, now, random},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use ring::{
    aead, agreement, hmac,
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair},
};
use std::time::Duration;

/// Where browsers take their alerts. A subscription names an address, and
/// nothing else on a network is ever contacted because a page named it.
const SERVICES: &[&str] = &[
    "web.push.apple.com",
    "fcm.googleapis.com",
    "updates.push.services.mozilla.com",
];
const FAMILIES: &[&str] = &[
    ".push.apple.com",
    ".notify.windows.com",
    ".push.services.mozilla.com",
];
/// Who sends, for a push service with a question. It names no person.
const SENDER: &str = "https://github.com/alinaos-org/alina-formation";
/// A check names a stand-in service here, so nothing leaves this computer.
const SYNTHETIC: &str = "FORMATION_SYNTHETIC_PUSH";
const FAILED: &str = "The alert could not be prepared.";

/// Split an endpoint into its origin and path, if a browser could have made it.
fn endpoint(url: &str) -> Option<(&str, &str)> {
    let rest = url.strip_prefix("https://")?;
    let (host, _) = rest.split_once('/')?;
    let plain = url.len() <= 2048 && url.bytes().all(|b| b.is_ascii_graphic());
    let known = SERVICES.contains(&host)
        || FAMILIES
            .iter()
            .any(|f| host.strip_suffix(f).is_some_and(|h| !h.is_empty()));
    let name = host
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'));
    (plain && known && name).then(|| url.split_at("https://".len() + host.len()))
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    B64.decode(text.trim_end_matches('=')).ok()
}

pub fn valid(push: &Push) -> bool {
    endpoint(&push.endpoint).is_some()
        && bytes(&push.p256dh).is_some_and(|k| k.len() == 65 && k[0] == 4)
        && bytes(&push.auth).is_some_and(|k| k.len() == 16)
}

/// The signing key, made the first time somebody asks for alerts.
fn key() -> Res<EcdsaKeyPair> {
    let mut saved = store::read()?.key;
    if saved.is_empty() {
        let made =
            EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new())
                .map_err(|_| FAILED)?;
        saved = store::change(|s| {
            if s.key.is_empty() {
                s.key = B64.encode(made.as_ref());
            }
            Ok(s.key.clone())
        })?;
    }
    EcdsaKeyPair::from_pkcs8(
        &ECDSA_P256_SHA256_FIXED_SIGNING,
        &bytes(&saved).ok_or(FAILED)?,
        &SystemRandom::new(),
    )
    .map_err(|_| FAILED.into())
}

/// What a page needs to subscribe.
pub fn public_key() -> Res<String> {
    Ok(B64.encode(key()?.public_key().as_ref()))
}

fn token(origin: &str) -> Res<String> {
    let key = key()?;
    let claims = serde_json::json!({"aud": origin, "exp": now() + 12 * 3600, "sub": SENDER});
    let text = format!(
        "{}.{}",
        B64.encode(br#"{"typ":"JWT","alg":"ES256"}"#),
        B64.encode(claims.to_string())
    );
    let signed = key
        .sign(&SystemRandom::new(), text.as_bytes())
        .map_err(|_| FAILED)?;
    Ok(format!(
        "vapid t={text}.{}, k={}",
        B64.encode(signed.as_ref()),
        B64.encode(key.public_key().as_ref())
    ))
}

fn mac(key: &[u8], parts: &[&[u8]]) -> hmac::Tag {
    let mut h = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, key));
    parts.iter().for_each(|p| h.update(p));
    h.sign()
}

/// RFC 8291 from the shared secret on, as one RFC 8188 record.
fn seal(
    secret: &[u8],
    theirs: &[u8],
    auth: &[u8],
    ours: &[u8],
    salt: [u8; 16],
    text: &[u8],
) -> Res<Vec<u8>> {
    let first = mac(auth, &[secret]);
    let input = mac(first.as_ref(), &[b"WebPush: info\0", theirs, ours, &[1]]);
    let start = mac(&salt, &[input.as_ref()]);
    let key = mac(start.as_ref(), &[b"Content-Encoding: aes128gcm\0", &[1]]);
    let nonce = mac(start.as_ref(), &[b"Content-Encoding: nonce\0", &[1]]);
    let key = aead::UnboundKey::new(&aead::AES_128_GCM, &key.as_ref()[..16]).map_err(|_| FAILED)?;
    let nonce =
        aead::Nonce::try_assume_unique_for_key(&nonce.as_ref()[..12]).map_err(|_| FAILED)?;
    let mut body = text.to_vec();
    body.push(2); // the last and only record
    aead::LessSafeKey::new(key)
        .seal_in_place_append_tag(nonce, aead::Aad::empty(), &mut body)
        .map_err(|_| FAILED)?;
    let mut out = salt.to_vec();
    out.extend(4096_u32.to_be_bytes());
    out.push(ours.len() as u8);
    out.extend(ours);
    out.extend(body);
    Ok(out)
}

fn encrypt(push: &Push, text: &[u8]) -> Res<Vec<u8>> {
    let random_source = SystemRandom::new();
    let private = agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &random_source)
        .map_err(|_| FAILED)?;
    let ours = private.compute_public_key().map_err(|_| FAILED)?;
    let theirs = bytes(&push.p256dh).ok_or(FAILED)?;
    let auth = bytes(&push.auth).ok_or(FAILED)?;
    let salt = random::<16>()?;
    let peer = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, &theirs);
    agreement::agree_ephemeral(private, &peer, |secret| {
        seal(secret, &theirs, &auth, ours.as_ref(), salt, text)
    })
    .map_err(|_| FAILED)?
}

#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    Yes,
    /// The browser took its subscription back.
    Gone,
    /// It may work later.
    Not,
}

/// Hand one alert to the push service. It keeps it for a day at most.
pub fn send(push: &Push, message: &serde_json::Value, urgent: bool) -> Res<Sent> {
    let (origin, path) = endpoint(&push.endpoint).ok_or(FAILED)?;
    let body = encrypt(push, message.to_string().as_bytes())?;
    let to = match std::env::var(SYNTHETIC) {
        Ok(base) => format!("{base}{path}"),
        Err(_) => push.endpoint.clone(),
    };
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(20)))
        .http_status_as_error(false)
        .max_redirects(0)
        .user_agent("Formation")
        .build()
        .into();
    let answer = agent
        .post(&to)
        .header("Authorization", token(origin)?)
        .header("Content-Encoding", "aes128gcm")
        .header("Content-Type", "application/octet-stream")
        .header("TTL", "86400")
        .header("Urgency", if urgent { "high" } else { "normal" })
        .send(&body[..]);
    Ok(match answer.map(|a| a.status().as_u16()) {
        Ok(200..=299) => Sent::Yes,
        Ok(404 | 410) => Sent::Gone,
        _ => Sent::Not,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 8291, section 5 and appendix A.
    #[test]
    fn the_published_example_comes_out_the_same() {
        let b = |t: &str| bytes(t).unwrap();
        let sealed = seal(
            &b("kyrL1jIIOHEzg3sM2ZWRHDRB62YACZhhSlknJ672kSs"),
            &b(
                "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
            ),
            &b("BTBZMqHH6r4Tts7J_aSIgg"),
            &b(
                "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8",
            ),
            b("DGv6ra1nlYgDCS1FRnbzlw").try_into().unwrap(),
            b"When I grow up, I want to be a watermelon",
        );
        assert_eq!(
            B64.encode(sealed.unwrap()),
            "DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN"
        );
    }

    #[test]
    fn only_the_push_services_of_browsers_are_contacted() {
        for good in [
            "https://web.push.apple.com/QGx",
            "https://fcm.googleapis.com/fcm/send/abc:def",
            "https://updates.push.services.mozilla.com/wpush/v2/g",
            "https://db5p.notify.windows.com/w/?token=x",
        ] {
            assert!(endpoint(good).is_some(), "{good}");
        }
        for bad in [
            "http://fcm.googleapis.com/x",
            "https://fcm.googleapis.com",
            "https://fcm.googleapis.com:444/x",
            "https://fcm.googleapis.com@evil.example/x",
            "https://fcm.googleapis.com.evil.example/x",
            "https://.push.apple.com/x",
            "https://127.0.0.1/x",
            "https://evil.example/.push.apple.com/",
            "https://evil.example#.push.apple.com/x",
            "https://web.push.apple.com/a b",
        ] {
            assert!(endpoint(bad).is_none(), "{bad}");
        }
    }
}
