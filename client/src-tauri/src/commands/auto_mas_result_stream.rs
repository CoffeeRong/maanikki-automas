//! Experimental dedicated-pipe framing. Not exposed to Tauri or the launcher.
//! A correctly framed result alone is neither authenticated nor an account ID.
use std::io::{self, Write};

const MAGIC: &[u8; 5] = b"MNKR\x01";
const MAX_BYTES: usize = 16_384;

/// Write one UTF-8 JSON payload as a length-delimited frame, then flush.
/// The caller must reserve the pipe exclusively and close it after this call.
/// The receiver treats a failed/partial write, any trailing byte, or no EOF as invalid.
pub(crate) fn write_result_frame(mut output: impl Write, json: &[u8]) -> io::Result<()> {
    if json.is_empty() || json.len() > MAX_BYTES || std::str::from_utf8(json).is_err() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid result payload",
        ));
    }
    output.write_all(MAGIC)?;
    output.write_all(&(json.len() as u32).to_be_bytes())?;
    output.write_all(json)?;
    output.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frames_are_big_endian_and_flushed() {
        let mut output = Vec::new();
        write_result_frame(&mut output, b"{}").unwrap();
        assert_eq!(output, b"MNKR\x01\x00\x00\x00\x02{}");
    }
    #[test]
    fn invalid_payload_never_writes_header() {
        for invalid in [&[][..], &[0xff][..], &vec![b'x'; MAX_BYTES + 1][..]] {
            let mut output = Vec::new();
            assert!(write_result_frame(&mut output, invalid).is_err());
            assert!(output.is_empty());
        }
    }
    #[test]
    fn propagate_partial_io_failure() {
        struct Broken;
        impl Write for Broken {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::Error::new(io::ErrorKind::BrokenPipe, "broken"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert_eq!(
            write_result_frame(Broken, b"{}").unwrap_err().kind(),
            io::ErrorKind::BrokenPipe
        );
    }
}
