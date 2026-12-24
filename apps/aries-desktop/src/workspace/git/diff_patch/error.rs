use thiserror::Error;

use crate::i18n::tools as text;

pub type Result<T> = std::result::Result<T, PatchError>;

#[derive(Debug, Error)]
pub enum PatchError {
    #[error("{}", text::patch_line_number())]
    InvalidLineNumber,
    #[error("{}", text::patch_empty())]
    PatchIsEmpty,
    #[error("{}", text::single_file_patch())]
    MultipleFiles,
    #[error("{}", text::duplicate_eof())]
    DuplicateEofMarker,
    #[error("{}", text::unsupported_patch_body())]
    UnsupportedPatchBody,
    #[error("{}", text::unterminated_patch_line())]
    PatchBodyLineIsNotTerminated,
    #[error("{}", text::hunk_count_mismatch())]
    HunkCountMismatch,
    #[error("{}", text::empty_selection())]
    EmptySelection,
    #[error("{}", text::selection_outside())]
    SelectionIsOutsideThePatch,
    #[error("{}", text::binary_reverse())]
    BinaryReverseUnsupported,
    #[error("{}", text::metadata_reverse())]
    MetadataReverseUnsupported,
    #[error("{}", text::empty_file_reverse())]
    EmptyFileModeUnsupported,
    #[error("{}", text::no_changed_lines())]
    NoChangedLines,
    #[error("{}", text::original_eof_conflict())]
    OriginalEofConflict,
    #[error("{}", text::modified_eof_conflict())]
    ModifiedEofConflict,
    #[error("{}", text::partial_hunk_coordinates())]
    InvalidPartialHunkCoordinates,
    #[error("{}", text::path_quoting())]
    UnsupportedPathQuoting,
    #[error("{}", text::selection_anchor())]
    SelectionAnchorIsOutsideThePatch,
    #[error("{}", text::selection_head())]
    SelectionHeadIsOutsideThePatch,
    #[error("{}", text::orphan_eof())]
    OrphanEofMarker,
    #[error("{}", text::empty_patch_line())]
    EmptyPatchLine,
    #[error("{}", text::original_overflow())]
    OriginalCoordinateOverflow,
    #[error("{}", text::modified_overflow())]
    ModifiedCoordinateOverflow,
    #[error("{}", text::missing_hunk())]
    MissingHunk,
    #[error("{}", text::no_source_lines())]
    PatchHasNoSourceLines,
    #[error("{}", text::missing_empty_delta())]
    MissingEmptyFileDelta,
    #[error("{}", text::missing_git_header())]
    MissingGitHeader,
    #[error("{}", text::missing_empty_mode())]
    MissingEmptyFileMode,
    #[error("{}", text::missing_empty_index())]
    MissingEmptyFileIndex,
    #[error("{}", text::invalid_empty_index())]
    InvalidEmptyFileIndex,
    #[error("{}", text::missing_empty_original_path())]
    MissingEmptyOriginalPath,
    #[error("{}", text::missing_empty_modified_path())]
    MissingEmptyModifiedPath,
    #[error("{}", text::missing_original_path())]
    MissingOriginalPath,
    #[error("{}", text::missing_modified_path())]
    MissingModifiedPath,
    #[error("{}", text::invalid_original_path())]
    InvalidOriginalPath,
    #[error("{}", text::invalid_modified_path())]
    InvalidModifiedPath,
    #[error("{}", text::invalid_hunk_header())]
    InvalidHunkHeader,
    #[error("{}", text::invalid_hunk_coordinates())]
    InvalidHunkCoordinates,
    #[error("{}", text::invalid_hunk_label())]
    InvalidHunkLabel,
    #[error("{operation}")]
    Git { operation: &'static str, source: git2::Error },
    #[error("{}", text::invalid_coordinate(value))]
    Coordinate { value: String, source: std::num::ParseIntError },
    #[error(transparent)]
    Partial { source: PartialPatchError },
}

impl PatchError {
    pub fn invalid_line_number() -> Self {
        Self::InvalidLineNumber
    }
    pub fn patch_is_empty() -> Self {
        Self::PatchIsEmpty
    }
    pub fn multiple_files() -> Self {
        Self::MultipleFiles
    }
    pub fn duplicate_eof_marker() -> Self {
        Self::DuplicateEofMarker
    }
    pub fn unsupported_patch_body() -> Self {
        Self::UnsupportedPatchBody
    }
    pub fn patch_body_line_is_not_terminated() -> Self {
        Self::PatchBodyLineIsNotTerminated
    }
    pub fn hunk_count_mismatch() -> Self {
        Self::HunkCountMismatch
    }
    pub fn empty_selection() -> Self {
        Self::EmptySelection
    }
    pub fn selection_is_outside_the_patch() -> Self {
        Self::SelectionIsOutsideThePatch
    }
    pub fn binary_reverse_unsupported() -> Self {
        Self::BinaryReverseUnsupported
    }
    pub fn metadata_reverse_unsupported() -> Self {
        Self::MetadataReverseUnsupported
    }
    pub fn empty_file_mode_unsupported() -> Self {
        Self::EmptyFileModeUnsupported
    }
    pub fn no_changed_lines() -> Self {
        Self::NoChangedLines
    }
    pub fn original_eof_conflict() -> Self {
        Self::OriginalEofConflict
    }
    pub fn modified_eof_conflict() -> Self {
        Self::ModifiedEofConflict
    }
    pub fn invalid_partial_hunk_coordinates() -> Self {
        Self::InvalidPartialHunkCoordinates
    }
    pub fn unsupported_path_quoting() -> Self {
        Self::UnsupportedPathQuoting
    }
    pub fn selection_anchor_is_outside_the_patch() -> Self {
        Self::SelectionAnchorIsOutsideThePatch
    }
    pub fn selection_head_is_outside_the_patch() -> Self {
        Self::SelectionHeadIsOutsideThePatch
    }
    pub fn orphan_eof_marker() -> Self {
        Self::OrphanEofMarker
    }
    pub fn empty_patch_line() -> Self {
        Self::EmptyPatchLine
    }
    pub fn original_coordinate_overflow() -> Self {
        Self::OriginalCoordinateOverflow
    }
    pub fn modified_coordinate_overflow() -> Self {
        Self::ModifiedCoordinateOverflow
    }
    pub fn missing_hunk() -> Self {
        Self::MissingHunk
    }
    pub fn patch_has_no_source_lines() -> Self {
        Self::PatchHasNoSourceLines
    }
    pub fn missing_empty_file_delta() -> Self {
        Self::MissingEmptyFileDelta
    }
    pub fn missing_git_header() -> Self {
        Self::MissingGitHeader
    }
    pub fn missing_empty_file_mode() -> Self {
        Self::MissingEmptyFileMode
    }
    pub fn missing_empty_file_index() -> Self {
        Self::MissingEmptyFileIndex
    }
    pub fn invalid_empty_file_index() -> Self {
        Self::InvalidEmptyFileIndex
    }
    pub fn missing_empty_original_path() -> Self {
        Self::MissingEmptyOriginalPath
    }
    pub fn missing_empty_modified_path() -> Self {
        Self::MissingEmptyModifiedPath
    }
    pub fn missing_original_path() -> Self {
        Self::MissingOriginalPath
    }
    pub fn missing_modified_path() -> Self {
        Self::MissingModifiedPath
    }
    pub fn invalid_original_path() -> Self {
        Self::InvalidOriginalPath
    }
    pub fn invalid_modified_path() -> Self {
        Self::InvalidModifiedPath
    }
    pub fn invalid_hunk_header() -> Self {
        Self::InvalidHunkHeader
    }
    pub fn invalid_hunk_coordinates() -> Self {
        Self::InvalidHunkCoordinates
    }
    pub fn invalid_hunk_label() -> Self {
        Self::InvalidHunkLabel
    }
    pub fn git(operation: &'static str, source: git2::Error) -> Self {
        Self::Git { operation, source }
    }
    pub fn coordinate(value: impl Into<String>, source: std::num::ParseIntError) -> Self {
        Self::Coordinate { value: value.into(), source }
    }
    pub fn partial(source: PartialPatchError) -> Self {
        Self::Partial { source }
    }
}

#[derive(Clone, Debug, Error)]
#[error("{}", self.label())]
pub enum PartialPatchError {
    Binary,
    Delta,
    FileMode,
    Metadata,
    NoTextHunks,
}
impl PartialPatchError {
    pub fn binary() -> Self {
        Self::Binary
    }
    pub fn delta() -> Self {
        Self::Delta
    }
    pub fn file_mode() -> Self {
        Self::FileMode
    }
    pub fn metadata() -> Self {
        Self::Metadata
    }
    pub fn no_text_hunks() -> Self {
        Self::NoTextHunks
    }
    pub fn label(&self) -> &'static str {
        match self {
            Self::Binary => text::partial_binary(),
            Self::Delta => text::partial_delta(),
            Self::FileMode => text::partial_file_mode(),
            Self::Metadata => text::partial_metadata(),
            Self::NoTextHunks => text::no_text_hunks(),
        }
    }
}
