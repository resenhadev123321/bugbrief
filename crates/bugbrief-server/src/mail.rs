//! Envio de e-mails transacionais via Resend (API HTTP).
//! Configuração por variáveis de ambiente: RESEND_API_KEY e RESEND_FROM.

use serde_json::json;

fn send_blocking(to: String, subject: String, text: String) -> Result<(), String> {
    let api_key = std::env::var("RESEND_API_KEY")
        .map_err(|_| "RESEND_API_KEY não configurada.".to_string())?;
    let from = std::env::var("RESEND_FROM")
        .map_err(|_| "RESEND_FROM não configurada.".to_string())?;

    if api_key.trim().is_empty() || from.trim().is_empty() {
        return Err("Remetente Resend não configurado.".into());
    }
    if from.to_ascii_lowercase().contains("@resend.dev") && std::env::var("RESEND_ALLOW_TEST_SENDER").as_deref() != Ok("true") {
        return Err("Remetente de teste bloqueado; configure domínio verificado.".into());
    }
    let body = json!({
        "from": from,
        "to": [to],
        "subject": subject,
        "text": text,
    });

    ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).build().post("https://api.resend.com/emails")
        .set("Authorization", &format!("Bearer {api_key}"))
        .send_json(body)
        .map(|_| ())
        .map_err(|_| "Resend recusou o envio ou está indisponível.".to_string())
}

/// Envia um código de verificação de 6 dígitos. Roda a chamada HTTP em thread bloqueante
/// para não travar o runtime assíncrono do Axum.
pub async fn send_registration_code(to: &str, code: &str) -> Result<(), String> {
    let subject = "Confirme seu e-mail no BugBrief".to_string();
    let text = format!("Seu código para confirmar o cadastro é {code}. Ele expira em 10 minutos. Se você não criou esta conta, ignore este e-mail.");
    let to = to.to_string();
    tokio::task::spawn_blocking(move || send_blocking(to, subject, text))
        .await
        .map_err(|e| format!("Falha interna ao enviar e-mail: {e}"))?
}
