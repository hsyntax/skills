use std::io::{self, ErrorKind, Read, Write};

#[derive(Debug, PartialEq, Eq)]
pub enum Status {
    NeedInput,
    NeedOutput,
    Complete(u64),
    Failed,
}

#[derive(Default)]
pub struct Relay {
    frames: u64,
}

pub fn pump(state: &mut Relay, input: &mut dyn Read, output: &mut dyn Write) -> io::Result<Status> {
    let mut header = [0; 2];
    while input.read(&mut header[..1])? != 0 {
        input.read_exact(&mut header[1..])?;
        let mut payload = vec![0; usize::from(u16::from_be_bytes(header))];
        input.read_exact(&mut payload)?;
        let mut check = [0];
        input.read_exact(&mut check)?;
        if payload.iter().fold(0, |sum, b| sum ^ b) != check[0] {
            return Err(ErrorKind::InvalidData.into());
        }
        output.write_all(&payload)?;
        output.flush()?;
        state.frames += 1;
    }
    Ok(Status::Complete(state.frames))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy() {
        let mut data = &[0, 3, 1, 2, 3, 0][..];
        let mut out = Vec::new();
        let result = pump(&mut Relay::default(), &mut data, &mut out);
        assert_eq!(result.unwrap(), Status::Complete(1));
        assert_eq!(out, [1, 2, 3]);
    }
}
