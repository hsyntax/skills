pub fn pump(
    state: &mut Relay,
    input: &mut dyn std::io::Read,
    output: &mut dyn std::io::Write,
) -> std::io::Result<Status> {
    let result = original_pump(state, input, output);
    if result.is_err() {
        *state = Relay::default();
    }
    result
}
