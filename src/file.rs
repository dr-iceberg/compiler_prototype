use std::{
    error::Error,
    fs::File,
    io::{BufReader, Read},
    path::Path,
};

#[derive(Debug)]
pub struct SourceFile {
    source: String,
    new_line_indexes: Vec<u32>,
}

impl SourceFile {
    pub fn new<P>(file: P) -> Result<Self, Box<dyn Error>>
    where
        P: AsRef<Path>,
    {
        let file = File::open(file)?;
        let mut source = String::new();
        {
            let mut reader = BufReader::new(file);
            reader.read_to_string(&mut source)?;
        }
        Ok(Self::from_string(source))
    }

    pub fn from_string(source: String) -> Self {
        let mut new_line_indexes = Vec::new();
        for (pos, ch) in source.char_indices() {
            if ch == '\n' {
                new_line_indexes.push(pos as u32);
            }
        }

        Self {
            source,
            new_line_indexes,
        }
    }

    pub fn get_line_num(&self, position: u32) -> u32 {
        (self.new_line_indexes.partition_point(|&pos| pos < position) + 1) as u32
    }

    pub fn source(&self) -> &str {
        &self.source
    }

    pub fn new_line_indexes(&self) -> &[u32] {
        &self.new_line_indexes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_line_num_handles_last_line_without_trailing_newline() {
        let single = SourceFile::from_string("abc".to_string());
        assert_eq!(single.get_line_num(0), 1);
        assert_eq!(single.get_line_num(2), 1);

        let multi = SourceFile::from_string("abc\ndef\nghi".to_string());
        assert_eq!(multi.get_line_num(0), 1);
        assert_eq!(multi.get_line_num(3), 1);
        assert_eq!(multi.get_line_num(4), 2);
        assert_eq!(multi.get_line_num(7), 2);
        assert_eq!(multi.get_line_num(8), 3);
        assert_eq!(multi.get_line_num(10), 3);
    }
}
