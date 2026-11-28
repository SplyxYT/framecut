#![forbid(unsafe_code)]

use std::{error::Error, fmt, io, path::PathBuf};
use windows::core::Error as WindowsError;

/// Результат операции Framecut, которая может завершиться ошибкой.
pub type Result<T> = std::result::Result<T, FramecutError>;

/// Причина сбоя с контекстом для диалога ошибок.
#[derive(Debug)]
pub enum FramecutError {
    /// Сбой WinAPI или COM. Исходная ошибка сохраняет HRESULT.
    Windows {
        /// Операция, при которой произошёл сбой.
        operation: &'static str,
        /// Ошибка, полученная непосредственно от Windows.
        source: WindowsError,
    },
    /// Ошибка чтения или записи локального файла.
    File {
        /// Операция над файлом.
        operation: &'static str,
        /// Путь в исходной кодировке операционной системы.
        path: PathBuf,
        /// Ошибка файловой системы.
        source: io::Error,
    },
    /// Ошибка компиляции HLSL во время работы приложения.
    Shader {
        /// Точка входа в шейдер.
        entry_point: &'static str,
        /// Ошибка D3DCompile.
        source: WindowsError,
        /// Текст диагностического буфера компилятора, если он доступен.
        diagnostic: String,
    },
    /// Обнаруженное приложением ограничение или недопустимое состояние.
    Message(&'static str),
}

impl fmt::Display for FramecutError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Windows { operation, source } => write!(out, "{operation}. {source}"),
            Self::File {
                operation,
                path,
                source,
            } => {
                write!(out, "{operation} «{}». {source}", path.display())
            }
            Self::Shader {
                entry_point,
                source,
                diagnostic,
            } => {
                write!(out, "Ошибка компиляции шейдера {entry_point}. {source}")?;
                let detail = diagnostic.trim();
                if !detail.is_empty() {
                    write!(out, "\n{detail}")?;
                }
                Ok(())
            }
            Self::Message(message) => out.write_str(message),
        }
    }
}

impl Error for FramecutError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Windows { source, .. } | Self::Shader { source, .. } => Some(source),
            Self::File { source, .. } => Some(source),
            Self::Message(_) => None,
        }
    }
}

impl From<WindowsError> for FramecutError {
    fn from(source: WindowsError) -> Self {
        Self::Windows {
            operation: "Ошибка Windows",
            source,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::HRESULT;

    #[test]
    fn shader_error_keeps_hresult_and_compiler_output() {
        let code = HRESULT::from_win32(87);
        let error = FramecutError::Shader {
            entry_point: "blur_horizontal",
            source: WindowsError::from_hresult(code),
            diagnostic: "  error X3000: syntax error\r\n".into(),
        };
        let source = error
            .source()
            .and_then(|cause| cause.downcast_ref::<WindowsError>());
        assert_eq!(source.map(WindowsError::code), Some(code));
        let message = error.to_string();
        assert!(message.contains("blur_horizontal"));
        assert!(message.ends_with("\nerror X3000: syntax error"));
    }

    #[test]
    fn file_error_retains_path_and_cause() {
        let path = PathBuf::from(r"C:\Снимки\кадр.png");
        let error = FramecutError::File {
            operation: "Не удалось сохранить",
            path: path.clone(),
            source: io::ErrorKind::PermissionDenied.into(),
        };
        assert!(error.to_string().contains(path.to_string_lossy().as_ref()));
        let source = error
            .source()
            .and_then(|cause| cause.downcast_ref::<io::Error>());
        assert_eq!(
            source.map(io::Error::kind),
            Some(io::ErrorKind::PermissionDenied)
        );
    }
}
