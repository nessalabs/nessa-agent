macro_rules! statement_code {
    ($error:ident, $refusal:expr, $older:ident) => {
        match $refusal {
            nessa_auth::domain::org_statement::StatementRefusal::Malformed => {
                $error::StatementMalformed
            }
            nessa_auth::domain::org_statement::StatementRefusal::BadSignature => {
                $error::StatementBadSignature
            }
            nessa_auth::domain::org_statement::StatementRefusal::WrongKind => {
                $error::StatementWrongKind
            }
            nessa_auth::domain::org_statement::StatementRefusal::UnknownSigner => {
                $error::StatementUnknownSigner
            }
            nessa_auth::domain::org_statement::StatementRefusal::OtherOrganization => {
                $error::StatementOtherOrganization
            }
            nessa_auth::domain::org_statement::StatementRefusal::OtherGateway => {
                $error::StatementOtherGateway
            }
            nessa_auth::domain::org_statement::StatementRefusal::OtherKey => {
                $error::StatementOtherKey
            }
            nessa_auth::domain::org_statement::StatementRefusal::NotYetValid => {
                $error::StatementNotYetValid
            }
            nessa_auth::domain::org_statement::StatementRefusal::Expired => {
                $error::StatementExpired
            }
            nessa_auth::domain::org_statement::StatementRefusal::TooLong => {
                $error::StatementTooLong
            }
            nessa_auth::domain::org_statement::StatementRefusal::Older => $error::$older,
        }
    };
}

pub(crate) use statement_code;
