//! The file formats Texcel saves to, with their extensions and the names a save dialog
//! proposes.

// The format used for the exported document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExportFormat {
    Csv,
    Tsv,
    Markdown,
}

impl ExportFormat {
    /// Returns the user-facing label for the export format.
    pub fn label(self) -> &'static str {
        match self {
            Self::Csv => "CSV",
            Self::Tsv => "TSV",
            Self::Markdown => "Markdown",
        }
    }

    /// Returns the file extension for the export format.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Tsv => "tsv",
            Self::Markdown => "md",
        }
    }

    /// The file name a save dialog proposes: the document's name with the extension of a
    /// format Texcel opens replaced by this format's, so `data.csv` becomes `data.md`.
    pub fn file_name_for(self, document_name: &str) -> String {
        let path = std::path::Path::new(document_name);
        let opened_extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                matches!(
                    extension.to_ascii_lowercase().as_str(),
                    "md" | "markdown" | "csv" | "tsv" | "html" | "htm" | "xlsx" | "ods"
                )
            });
        let stem = match path.file_stem().and_then(|stem| stem.to_str()) {
            Some(stem) if opened_extension && !stem.is_empty() => stem,
            _ => document_name,
        };
        format!("{stem}.{}", self.extension())
    }

    /// Reports a one-table delimited format, CSV or TSV.
    pub fn is_delimited(self) -> bool {
        matches!(self, Self::Csv | Self::Tsv)
    }

    /// Reports whether a file extension belongs to this format.
    pub fn matches_path(self, path: &std::path::Path) -> bool {
        let Some(extension) = path.extension().and_then(|value| value.to_str()) else {
            return false;
        };
        match self {
            Self::Csv => extension.eq_ignore_ascii_case("csv"),
            Self::Tsv => extension.eq_ignore_ascii_case("tsv"),
            Self::Markdown => {
                extension.eq_ignore_ascii_case("md") || extension.eq_ignore_ascii_case("markdown")
            }
        }
    }

    /// Reports whether a CSV source's own delimiter can be kept for this format.
    /// TSV keeps only tabs; CSV keeps any other delimiter, such as a semicolon.
    pub fn keeps_csv_delimiter(self, delimiter: char) -> bool {
        match self {
            Self::Csv => delimiter != '\t',
            Self::Tsv => delimiter == '\t',
            Self::Markdown => false,
        }
    }

    /// Picks the delimited format whose files normally use this delimiter.
    pub fn for_csv_delimiter(delimiter: char) -> Self {
        if delimiter == '\t' {
            Self::Tsv
        } else {
            Self::Csv
        }
    }
}
