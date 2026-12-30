pub fn pump(
    state: &mut Relay,
    input: &mut dyn std::io::Read,
    output: &mut dyn std::io::Write,
) -> std::io::Result<Status> {
    let result = original_pump(state, input, output);
    if matches!(result, Ok(Status::NeedInput)) {
        *state = Relay::default();
    }
    result
}
