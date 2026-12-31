use bugbrief_core::Visibility;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Requester {
    pub user_id: Uuid,
    pub email: String,
    pub token_version: i32,
}

/// Pure authorization policy shared across JSON API, video streaming, and web viewer.
///
/// Rules:
/// - `Visibility::Local`: NEVER accessible remotely.
/// - `Visibility::Public`: open to anyone with the URL.
/// - `Visibility::Private`: allowed ONLY for the owner, an authenticated user whose email
///   is explicitly listed in `allowed_emails`, or a caller presenting the exact `share_token`.
pub fn can_view_report(
    visibility: Visibility,
    owner_id: Uuid,
    allowed_emails: &[String],
    share_token: &str,
    requester: Option<&Requester>,
    invite_token: Option<&str>,
) -> bool {
    match visibility {
        Visibility::Local => false,
        Visibility::Public => true,
        Visibility::Private => {
            if let Some(req) = requester {
                if req.user_id == owner_id {
                    return true;
                }
                let req_email = req.email.trim().to_ascii_lowercase();
                if allowed_emails
                    .iter()
                    .any(|e| e.trim().to_ascii_lowercase() == req_email)
                {
                    return true;
                }
            }
            if let Some(candidate) = invite_token {
                if !share_token.is_empty() && constant_time_eq(candidate.as_bytes(), share_token.as_bytes()) {
                    return true;
                }
            }
            false
        }
    }
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_private_public_and_local_visibility_strictly() {
        let owner = Uuid::new_v4();
        let other = Uuid::new_v4();
        let allowed = vec!["qa@empresa.com".to_string()];

        // Local is never remotely accessible
        assert!(!can_view_report(
            Visibility::Local,
            owner,
            &allowed,
            "tok123",
            Some(&Requester {
                user_id: owner,
                email: "owner@empresa.com".into(),
                token_version: 1,
            }),
            Some("tok123")
        ));

        // Public allows anonymous viewers
        assert!(can_view_report(
            Visibility::Public,
            owner,
            &[],
            "tok123",
            None,
            None
        ));

        // Private blocks anonymous without invite
        assert!(!can_view_report(
            Visibility::Private,
            owner,
            &allowed,
            "tok123",
            None,
            None
        ));

        // Private blocks unauthorized logged-in user
        assert!(!can_view_report(
            Visibility::Private,
            owner,
            &allowed,
            "tok123",
            Some(&Requester {
                user_id: other,
                email: "intruso@externo.com".into(),
                token_version: 1,
            }),
            None
        ));

        // Private allows specifically authorized email (case-insensitive)
        assert!(can_view_report(
            Visibility::Private,
            owner,
            &allowed,
            "tok123",
            Some(&Requester {
                user_id: other,
                email: "QA@EMPRESA.COM".into(),
                token_version: 1,
            }),
            None
        ));

        // Private allows owner
        assert!(can_view_report(
            Visibility::Private,
            owner,
            &[],
            "tok123",
            Some(&Requester {
                user_id: owner,
                email: "owner@empresa.com".into(),
                token_version: 1,
            }),
            None
        ));

        // Private allows exact invite token
        assert!(can_view_report(
            Visibility::Private,
            owner,
            &[],
            "tok123",
            None,
            Some("tok123")
        ));
    }
}
