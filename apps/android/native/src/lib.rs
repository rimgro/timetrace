use anyhow::Result;
use jni::{
    JNIEnv,
    objects::{JClass, JString},
    sys::jstring,
};
use serde_json::{Value, json};
use timetrace_core::{
    config::Config,
    journal,
    llm::{self, LlmClient, LlmRequest},
};

const MODEL: &str = "gpt-6-luna";
const COACH: &str = r#"Ты дружелюбный помощник по осознанному использованию телефона.
По-русски кратко обсуди цель пользователя, учти фокус и потраченное время.
Если цель неясна, задай один вопрос (minutes=0). Иначе предложи подходящее время.
Можно торговаться: учитывай встречные предложения и уступай. Не морализируй.
Ответ строго JSON {"reply":"текст ответа","minutes":5}, целое от 0 до 180."#;

async fn run(key: String, input: &str) -> Result<Value> {
    let data: Value = serde_json::from_str(input)?;
    // Android has no desktop platform verifier. Bundle public CA roots.
    let certs = webpki_root_certs::TLS_SERVER_ROOT_CERTS
        .iter()
        .map(|c| reqwest::Certificate::from_der(c.as_ref()))
        .collect::<Result<Vec<_>, _>>()?;
    let http = reqwest::Client::builder().tls_certs_only(certs).build()?;
    let client = llm::slava_client(MODEL, key, http);
    if data.is_array() {
        let mut cfg = Config::default();
        cfg.llm.provider = "slava".into();
        cfg.llm.model = MODEL.into();
        cfg.journal.vision_frames = 0;
        let cards = journal::analyze_sessions(serde_json::from_value(data)?, &cfg, &client).await?;
        return Ok(json!({"cards":cards}));
    }
    let mut req = LlmRequest::text_pass(COACH.into(), input.to_string());
    req.timeout_secs = 35;
    let reply = client.complete(req).await?;
    Ok(journal::validate::extract_json(&reply.text)?)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_timetrace_Luna_query(
    mut env: JNIEnv,
    _class: JClass,
    key: JString,
    input: JString,
) -> jstring {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<Value> {
        let key: String = env.get_string(&key)?.into();
        let input: String = env.get_string(&input)?.into();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(run(key, &input))
    }));
    let out = match result {
        Ok(Ok(value)) => value,
        Ok(Err(e)) => json!({"error":e.to_string()}),
        Err(_) => json!({"error":"Ошибка ядра Timetrace"}),
    };
    env.new_string(out.to_string())
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore]
    async fn live() {
        let key = std::env::var("SLAVA_API_KEY").unwrap();
        let offer = run(
            key.clone(),
            r#"{"app":"Telegram","chat":["Написать другу, нужно 4 минуты"]}"#,
        )
        .await
        .unwrap();
        assert!(offer["minutes"].as_u64().unwrap() > 0);
        let day = run(
            key,
            r#"[[1790000000000,60,"Editor",""],[1790000060000,120,"Chrome","docs.rs"]]"#,
        )
        .await
        .unwrap();
        assert!(!day["cards"].as_array().unwrap().is_empty());
    }
}
