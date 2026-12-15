use std::io::Write;

use er::{Er, ErContextExt as _, ErResult};

#[derive(Er)]
pub(crate) struct WriteOutputError;

pub(crate) fn write_output(mut output: impl Write, text: &str) -> ErResult<(), WriteOutputError> {
    output.write_all(text.as_bytes()).er(())?;
    output.flush().er(())
}
