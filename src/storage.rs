//! Private, single-host immutable object store. Client names never form paths.
use std::{io, path::{Path,PathBuf}, sync::Arc};
use tokio::{fs, io::{AsyncReadExt,AsyncSeekExt,AsyncWriteExt}, sync::{Mutex,Semaphore}};
use sha2::{Digest,Sha256};
use uuid::Uuid;

pub const MAX_BYTES:u64=25*1024*1024;
pub type SharedStorage=Arc<LocalStorage>;
pub struct LocalStorage {
    root:PathBuf,
    _lock:std::fs::File,
    pub(crate) publish_gate:Mutex<()>,
    pub(crate) uploads:Semaphore,
}
fn invalid()->io::Error {io::Error::new(io::ErrorKind::InvalidData,"invalid storage object")}
fn regular(path:&Path)->io::Result<()> {if std::fs::symlink_metadata(path)?.file_type().is_file(){Ok(())}else{Err(invalid())}}
fn sync_dir(root:&Path)->io::Result<()> {
    #[cfg(unix)] {std::fs::File::open(root)?.sync_all()?;}
    #[cfg(not(unix))] {let _=root;}
    Ok(())
}
impl LocalStorage {
    pub fn open(root:impl AsRef<Path>)->io::Result<SharedStorage> {
        let root=root.as_ref(); std::fs::create_dir_all(root)?;
        if !std::fs::symlink_metadata(root)?.file_type().is_dir(){return Err(invalid());}
        let root=root.canonicalize()?;
        #[cfg(unix)] {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&root,std::fs::Permissions::from_mode(0o700))?;
        }
        let lock_path=root.join(".storage.lock");
        match regular(&lock_path) {Ok(())=>{},Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}
        let lock=std::fs::OpenOptions::new().read(true).write(true).create(true).truncate(false).open(lock_path)?;
        fs2::FileExt::try_lock_exclusive(&lock)?;
        // Exclusive process lock: no upload is running at startup. A staged DB
        // reservation is never ready until the final object has been synced.
        for entry in std::fs::read_dir(&root)? {
            let entry=entry?; let name=entry.file_name(); let name=name.to_string_lossy();
            if let Some(id)=name.strip_suffix(".part") {if Uuid::parse_str(id).is_ok() {regular(&entry.path())?;std::fs::remove_file(entry.path())?;}}
        }
        sync_dir(&root)?;
        Ok(Arc::new(Self{root,_lock:lock,publish_gate:Mutex::new(()),uploads:Semaphore::new(4)}))
    }
    fn final_path(&self,key:Uuid)->PathBuf {self.root.join(format!("{key}.blob"))}
    pub async fn stage(&self)->io::Result<Staged> {
        let key=Uuid::new_v4();let path=self.root.join(format!("{key}.part"));
        let mut options=std::fs::OpenOptions::new();options.create_new(true).write(true);
        #[cfg(unix)] {use std::os::unix::fs::OpenOptionsExt;options.mode(0o600);}
        let file=fs::File::from_std(options.open(&path)?);
        Ok(Staged{key,path,file:Some(file),size:0,hash:Sha256::new()})
    }
    pub async fn publish(&self,stage:&mut Staged)->io::Result<()> {
        let file=stage.file.take().ok_or_else(invalid)?;file.sync_all().await?;drop(file);
        // Same-filesystem hard link is atomic and fails rather than overwriting.
        // A crash can leave both names; startup removes only the .part name.
        fs::hard_link(&stage.path,self.final_path(stage.key)).await?;
        sync_dir(&self.root)?;
        fs::remove_file(&stage.path).await?;
        sync_dir(&self.root)
    }
    pub async fn open_verified(&self,key:Uuid,size:i64,hash:&[u8])->io::Result<fs::File> {
        let path=self.final_path(key);regular(&path)?;
        let mut file=fs::File::open(path).await?;
        if size<0||size as u64>MAX_BYTES||file.metadata().await?.len()!=size as u64 {return Err(invalid());}
        let mut digest=Sha256::new();let mut buf=vec![0u8;64*1024];let mut total=0u64;
        loop {let n=file.read(&mut buf).await?;if n==0{break;}total+=n as u64;if total>size as u64{return Err(invalid());}digest.update(&buf[..n]);}
        if total!=size as u64||&digest.finalize()[..]!=hash{return Err(invalid());}
        file.seek(std::io::SeekFrom::Start(0)).await?;Ok(file)
    }
    pub async fn remove(&self,key:Uuid)->io::Result<()> {
        for path in [self.final_path(key),self.root.join(format!("{key}.part"))] {
            match regular(&path) {Ok(())=>{fs::remove_file(path).await?;},Err(e) if e.kind()==io::ErrorKind::NotFound=>{},Err(e)=>return Err(e)}
        }
        sync_dir(&self.root)
    }
    pub fn usable(&self)->bool {std::fs::symlink_metadata(&self.root).is_ok_and(|m| m.file_type().is_dir())&&regular(&self.root.join(".storage.lock")).is_ok()}
}
pub struct Staged {pub key:Uuid,path:PathBuf,file:Option<fs::File>,pub size:u64,hash:Sha256}
impl Staged {
    pub async fn append(&mut self,bytes:&[u8])->io::Result<()> {
        if self.size.saturating_add(bytes.len() as u64)>MAX_BYTES{return Err(invalid());}
        self.file.as_mut().ok_or_else(invalid)?.write_all(bytes).await?;
        self.size+=bytes.len() as u64;self.hash.update(bytes);Ok(())
    }
    pub fn digest(&self)->Vec<u8>{self.hash.clone().finalize().to_vec()}
}
impl Drop for Staged {fn drop(&mut self){drop(self.file.take());let _=std::fs::remove_file(&self.path);}}

pub async fn reconcile(pool:&sqlx::PgPool,storage:&LocalStorage)->std::result::Result<(),sqlx::Error> {
    let _gate=storage.publish_gate.lock().await;
    let jobs:Vec<(Uuid,Uuid)>=sqlx::query_as("SELECT job_id,object_key FROM public.storage_cleanup_due()").fetch_all(pool).await?;
    for (job,key) in jobs {
        let success=storage.remove(key).await.is_ok();
        if !success {tracing::warn!("attachment cleanup pending retry");}
        sqlx::query("SELECT public.storage_cleanup_result($1,$2)").bind(job).bind(success).execute(pool).await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test] async fn immutable_roundtrip_and_recovery() {
        let root=std::env::temp_dir().join(format!("notes-storage-{}",Uuid::new_v4()));
        let store=LocalStorage::open(&root).unwrap();assert!(LocalStorage::open(&root).is_err());
        let mut s=store.stage().await.unwrap();s.append(b"abc").await.unwrap();let key=s.key;let hash=s.digest();
        store.publish(&mut s).await.unwrap();drop(s);
        let mut f=store.open_verified(key,3,&hash).await.unwrap();let mut b=Vec::new();f.read_to_end(&mut b).await.unwrap();assert_eq!(b,b"abc");drop(f);
        assert!(store.open_verified(key,3,&[0;32]).await.is_err());
        let orphan=Uuid::new_v4();std::fs::write(root.join(format!("{orphan}.part")),b"incomplete").unwrap();drop(store);
        let store=LocalStorage::open(&root).unwrap();assert!(!root.join(format!("{orphan}.part")).exists());assert!(store.open_verified(key,3,&hash).await.is_ok());
        store.remove(key).await.unwrap();store.remove(key).await.unwrap();drop(store);std::fs::remove_dir_all(root).unwrap();
    }
    #[tokio::test] async fn rejects_oversize_and_symlink_objects() {
        let root=std::env::temp_dir().join(format!("notes-storage-limit-{}",Uuid::new_v4()));
        let store=LocalStorage::open(&root).unwrap();let mut stage=store.stage().await.unwrap();
        stage.size=MAX_BYTES;assert!(stage.append(b"x").await.is_err());drop(stage);
        #[cfg(unix)] {
            let key=Uuid::new_v4();let outside=std::env::temp_dir().join(format!("notes-outside-{}",Uuid::new_v4()));
            std::fs::write(&outside,b"outside").unwrap();std::os::unix::fs::symlink(&outside,store.final_path(key)).unwrap();
            assert!(store.open_verified(key,7,&[0;32]).await.is_err());assert!(store.remove(key).await.is_err());
            assert_eq!(std::fs::read(&outside).unwrap(),b"outside");std::fs::remove_file(&outside).unwrap();
            std::fs::remove_file(store.final_path(key)).unwrap();
        }
        drop(store);std::fs::remove_dir_all(root).unwrap();
    }

}
