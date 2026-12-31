use crate::redact::{is_sensitive_input_field, redact_input_value, redact_text, redact_url};
use crate::schema::{Step, StepKind};
use serde::{Deserialize, Serialize};

/// Raw DOM/CLI event input normalized into a safe, human-readable `Step`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RawStepInput {
    pub id: String,
    pub timestamp: String,
    pub kind: StepKind,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub input_type: Option<String>,
    #[serde(default)]
    pub input_name: Option<String>,
    #[serde(default)]
    pub input_id: Option<String>,
    #[serde(default)]
    pub autocomplete: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
}

/// Converts a raw captured event into a redacted, Portuguese-formatted `Step`.
pub fn build_step(raw: &RawStepInput) -> Step {
    let clean_url = raw.url.as_deref().map(redact_url);
    let clean_target = raw.selector.as_deref().map(redact_text);

    let summary = match raw.kind {
        StepKind::Click => {
            let label = raw
                .label
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(redact_text);
            match (label, clean_target.as_deref()) {
                (Some(lbl), Some(sel)) if lbl != sel => format!("Clicou em \"{lbl}\" (`{sel}`)"),
                (Some(lbl), _) => format!("Clicou em \"{lbl}\""),
                (None, Some(sel)) => format!("Clicou em `{sel}`"),
                (None, None) => "Clicou em elemento da página".to_string(),
            }
        }
        StepKind::Navigate => match clean_url.as_deref() {
            Some(u) => format!("Navegou para `{u}`"),
            None => "Navegou para nova rota".to_string(),
        },
        StepKind::Input => {
            let field_desc = raw
                .label
                .as_deref()
                .or(raw.input_name.as_deref())
                .or(raw.input_id.as_deref())
                .or(raw.selector.as_deref())
                .unwrap_or("campo");
            let clean_field = redact_text(field_desc);

            let sensitive = is_sensitive_input_field(
                raw.input_type.as_deref(),
                raw.input_name.as_deref(),
                raw.input_id.as_deref(),
                raw.autocomplete.as_deref(),
                raw.label.as_deref(),
            );

            if sensitive {
                format!("Preencheu campo sensível \"{clean_field}\" (valor omitido)")
            } else if let Some(val) = raw.value.as_deref().filter(|v| !v.trim().is_empty()) {
                let safe_val = redact_input_value(
                    raw.input_type.as_deref(),
                    raw.input_name.as_deref(),
                    raw.input_id.as_deref(),
                    raw.autocomplete.as_deref(),
                    raw.label.as_deref(),
                    val,
                );
                format!("Preencheu \"{clean_field}\" com \"{safe_val}\"")
            } else {
                format!("Preencheu campo \"{clean_field}\"")
            }
        }
        StepKind::Note => {
            let note = raw
                .text
                .as_deref()
                .or(raw.label.as_deref())
                .unwrap_or("")
                .trim();
            redact_text(note)
        }
        StepKind::Error => {
            let err = raw
                .text
                .as_deref()
                .or(raw.label.as_deref())
                .unwrap_or("Erro capturado")
                .trim();
            format!("Erro capturado: {}", redact_text(err))
        }
    };

    Step {
        id: raw.id.clone(),
        timestamp: raw.timestamp.clone(),
        kind: raw.kind,
        summary,
        target: clean_target,
        url: clean_url,
        included: true,
    }
}

pub fn format_step_line(index: usize, step: &Step) -> String {
    let ts = short_time(&step.timestamp);
    if ts.is_empty() {
        format!("{index}. {}", step.summary)
    } else {
        format!("{index}. `[{ts}]` {}", step.summary)
    }
}

fn short_time(iso: &str) -> &str {
    // Extract HH:MM:SS from ISO-8601 timestamps like 2026-12-31T12:34:56.789Z
    if let Some((_, time_part)) = iso.split_once('T') {
        let end = time_part
            .find(['.', 'Z', '+', '-'])
            .unwrap_or(time_part.len());
        let slice = &time_part[..end];
        if slice.len() >= 8 {
            return &slice[..8];
        }
        return slice;
    }
    ""
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_click_and_navigate_steps_with_redacted_urls() {
        let click = build_step(&RawStepInput {
            id: "s1".into(),
            timestamp: "2026-12-31T12:00:01.000Z".into(),
            kind: StepKind::Click,
            label: Some("Salvar alterações".into()),
            selector: Some("button#save-btn".into()),
            url: Some("https://app.test/settings?token=topsecret".into()),
            input_type: None,
            input_name: None,
            input_id: None,
            autocomplete: None,
            value: None,
            text: None,
        });
        assert_eq!(click.summary, "Clicou em \"Salvar alterações\" (`button#save-btn`)");
        assert_eq!(
            click.url.as_deref(),
            Some("https://app.test/settings?token=[REDACTED]")
        );
        assert_eq!(
            format_step_line(1, &click),
            "1. `[12:00:01]` Clicou em \"Salvar alterações\" (`button#save-btn`)"
        );

        let nav = build_step(&RawStepInput {
            id: "s2".into(),
            timestamp: "2026-12-31T12:00:05.000Z".into(),
            kind: StepKind::Navigate,
            label: None,
            selector: None,
            url: Some("https://app.test/checkout?api_key=12345&step=2".into()),
            input_type: None,
            input_name: None,
            input_id: None,
            autocomplete: None,
            value: None,
            text: None,
        });
        assert!(!nav.summary.contains("12345"));
        assert!(nav.summary.contains("api_key=[REDACTED]"));
        assert!(nav.summary.contains("step=2"));
    }

    #[test]
    fn never_records_password_or_email_values_in_steps() {
        let pass_step = build_step(&RawStepInput {
            id: "s3".into(),
            timestamp: "2026-12-31T12:01:00.000Z".into(),
            kind: StepKind::Input,
            label: Some("Senha".into()),
            selector: Some("input[name=password]".into()),
            url: None,
            input_type: Some("password".into()),
            input_name: Some("password".into()),
            input_id: Some("pwd".into()),
            autocomplete: Some("current-password".into()),
            value: Some("MinhaSenhaUltraSecreta!123".into()),
            text: None,
        });
        assert!(!pass_step.summary.contains("MinhaSenhaUltraSecreta"));
        assert!(pass_step.summary.contains("valor omitido"));

        let email_step = build_step(&RawStepInput {
            id: "s4".into(),
            timestamp: "2026-12-31T12:01:02.000Z".into(),
            kind: StepKind::Input,
            label: Some("E-mail".into()),
            selector: Some("input[type=email]".into()),
            url: None,
            input_type: Some("email".into()),
            input_name: Some("email".into()),
            input_id: None,
            autocomplete: Some("email".into()),
            value: Some("cliente@empresa.com.br".into()),
            text: None,
        });
        assert!(!email_step.summary.contains("cliente@empresa.com.br"));
        assert!(email_step.summary.contains("valor omitido"));
    }
}
