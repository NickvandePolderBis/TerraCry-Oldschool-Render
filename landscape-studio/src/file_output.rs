use std::{
    io::{self, BufWriter, Write},
    path::Path,
};

pub fn write(
    path: &Path,
    write_contents: impl FnOnce(&mut dyn Write) -> io::Result<()>,
) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut temporary = tempfile::NamedTempFile::new_in(parent)?;
    let mut output = BufWriter::new(temporary.as_file_mut());
    write_contents(&mut output)?;
    output.flush()?;
    drop(output);
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}
