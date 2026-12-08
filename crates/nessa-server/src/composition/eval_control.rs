pub fn eval_control(serving: bool) -> Result<Option<nessa_eval_control::Running>, String> {
    if !serving {
        return Ok(None);
    }
    let folder = std::env::var_os("NESSA_EVAL_CONTROL")
        .map(std::path::PathBuf::from)
        .ok_or("an eval build serves only in an eval world: NESSA_EVAL_CONTROL is not set")?;
    let process = std::env::var("NESSA_EVAL_PROCESS").unwrap_or_else(|_| "gateway".to_owned());
    nessa_eval_control::start(&folder, &process)
        .map(Some)
        .map_err(|error| error.to_string())
}
