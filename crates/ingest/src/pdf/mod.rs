use crate::{Document, IngestError};
pub fn read(_bytes: Vec<u8>, _title: String) -> Result<Document, IngestError> {
    Err(IngestError::Unsupported("a PDF".to_string()))
}
