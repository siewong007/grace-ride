//! Storage abstraction for uploaded files and generated image thumbnails.
//!
//! Decouples `routes::files` and housekeeping from direct filesystem paths so deployments
//! can swap in object storage backends without rewriting handlers or authorization logic.

use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
};

use tokio::io::AsyncReadExt;

pub type StorageFuture<'a, T> = Pin<Box<dyn Future<Output = anyhow::Result<T>> + Send + 'a>>;

pub trait FileStorage: Send + Sync {
    fn put<'a>(&'a self, key: &'a str, data: &'a [u8]) -> StorageFuture<'a, ()>;
    fn read_bytes<'a>(&'a self, key: &'a str) -> StorageFuture<'a, Vec<u8>>;
    fn open<'a>(&'a self, key: &'a str) -> StorageFuture<'a, tokio::fs::File>;
    fn delete<'a>(&'a self, key: &'a str) -> StorageFuture<'a, ()>;
    fn put_thumb<'a>(&'a self, key: &'a str, data: &'a [u8]) -> StorageFuture<'a, ()>;
    fn open_thumb<'a>(&'a self, key: &'a str) -> StorageFuture<'a, tokio::fs::File>;
    fn exists_thumb<'a>(&'a self, key: &'a str) -> StorageFuture<'a, bool>;
}

#[derive(Clone, Debug)]
pub struct LocalFileStorage {
    root: PathBuf,
}

impl LocalFileStorage {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn resolve(&self, key: &str) -> anyhow::Result<PathBuf> {
        crate::routes::files::safe_upload_path(&self.root, key)
    }

    fn resolve_thumb(&self, key: &str) -> anyhow::Result<PathBuf> {
        let thumbs_dir = self.root.join(".thumbs");
        if let Ok(meta) = std::fs::symlink_metadata(&thumbs_dir) {
            if meta.file_type().is_symlink() {
                anyhow::bail!("refusing symlink thumbnails directory");
            }
        }
        crate::routes::files::safe_upload_path(&thumbs_dir, key)
    }
}

impl FileStorage for LocalFileStorage {
    fn put<'a>(&'a self, key: &'a str, data: &'a [u8]) -> StorageFuture<'a, ()> {
        Box::pin(async move {
            let path = self.resolve(key)?;
            tokio::fs::create_dir_all(&self.root).await?;
            tokio::fs::write(&path, data).await?;
            Ok(())
        })
    }

    fn read_bytes<'a>(&'a self, key: &'a str) -> StorageFuture<'a, Vec<u8>> {
        Box::pin(async move {
            let path = self.resolve(key)?;
            let mut file = tokio::fs::File::open(&path).await?;
            let mut buf = Vec::new();
            file.read_to_end(&mut buf).await?;
            Ok(buf)
        })
    }

    fn open<'a>(&'a self, key: &'a str) -> StorageFuture<'a, tokio::fs::File> {
        Box::pin(async move {
            let path = self.resolve(key)?;
            Ok(tokio::fs::File::open(&path).await?)
        })
    }

    fn delete<'a>(&'a self, key: &'a str) -> StorageFuture<'a, ()> {
        Box::pin(async move {
            let path = self.resolve(key)?;
            if let Err(e) = tokio::fs::remove_file(&path).await {
                if e.kind() != std::io::ErrorKind::NotFound {
                    return Err(e.into());
                }
            }
            if let Ok(thumb) = self.resolve_thumb(key) {
                let _ = tokio::fs::remove_file(&thumb).await;
            }
            Ok(())
        })
    }

    fn put_thumb<'a>(&'a self, key: &'a str, data: &'a [u8]) -> StorageFuture<'a, ()> {
        Box::pin(async move {
            let path = self.resolve_thumb(key)?;
            tokio::fs::create_dir_all(self.root.join(".thumbs")).await?;
            tokio::fs::write(&path, data).await?;
            Ok(())
        })
    }

    fn open_thumb<'a>(&'a self, key: &'a str) -> StorageFuture<'a, tokio::fs::File> {
        Box::pin(async move {
            let path = self.resolve_thumb(key)?;
            Ok(tokio::fs::File::open(&path).await?)
        })
    }

    fn exists_thumb<'a>(&'a self, key: &'a str) -> StorageFuture<'a, bool> {
        Box::pin(async move {
            let path = self.resolve_thumb(key)?;
            Ok(tokio::fs::try_exists(&path).await.unwrap_or(false))
        })
    }
}
