use crate::agents::application::{
    CaptureCancel, CaptureRequest, LoginShell, ShellError, ShellReport,
};
pub use nessa_login_shell::AccountLoginShell;

impl LoginShell for AccountLoginShell {
    fn capture(
        &self,
        request: &CaptureRequest,
        cancel: &CaptureCancel,
    ) -> Result<ShellReport, ShellError> {
        AccountLoginShell::capture(self, &request.question(), cancel)
    }
}
