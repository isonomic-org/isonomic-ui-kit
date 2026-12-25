// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The port's transport: a Unix socket that only its owner can reach.
//!
//! Each connection is read one line at a time. A line is handed to the
//! application's foreground task with a way to answer it, and the answer is
//! written back as one line before the next line is read, so a client sees
//! its answers in the order it asked.

#[cfg(unix)]
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::{
    io,
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

/// The longest socket path the port binds, in bytes. The platforms' socket
/// address holds 104 or 108 bytes; staying under 100 leaves room on both.
pub const MAX_SOCKET_PATH: usize = 99;

/// The longest request line the port reads, in bytes.
#[cfg(unix)]
pub(crate) const MAX_LINE: u64 = 1 << 20;

/// One request line and where its answer goes.
pub(crate) struct Incoming {
    pub request: String,
    pub reply: mpsc::Sender<String>,
}

/// A bound socket. Dropping it stops accepting and removes the socket file.
pub(crate) struct Server {
    path: PathBuf,
    stop: Arc<AtomicBool>,
}

impl Server {
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        #[cfg(unix)]
        {
            // Wake the accepting thread so it sees the stop.
            let _ = std::os::unix::net::UnixStream::connect(&self.path);
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

/// Binds the socket at `path` and starts accepting connections.
#[cfg(unix)]
pub(crate) fn bind(path: &Path) -> io::Result<(Server, smol::channel::Receiver<Incoming>)> {
    use std::os::unix::{
        fs::{FileTypeExt as _, MetadataExt as _, PermissionsExt as _},
        net::{UnixListener, UnixStream},
    };

    let name = path
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "socket path has no name"))?;
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    // An absolute path, so the socket can still be found to stop the port
    // after the process changes its working folder.
    let parent = std::fs::canonicalize(&parent)?;
    let path = parent.join(name);
    // The socket is bound under a temporary name first; both must fit.
    let temporary = parent.join(format!(".{}.b", std::process::id()));
    let len = path.as_os_str().len().max(temporary.as_os_str().len());
    if len > MAX_SOCKET_PATH {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!(
                "{} needs {len} bytes with its folder resolved; the port binds at most {MAX_SOCKET_PATH}",
                path.display()
            ),
        ));
    }
    let path = path.as_path();
    let folder = std::fs::metadata(&parent)?;
    let mode = folder.permissions().mode();
    if mode & 0o022 != 0 {
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} can be written by others (mode {:o}); put the socket in a folder only its owner can write",
                parent.display(),
                mode & 0o777
            ),
        ));
    }
    if let Ok(meta) = std::fs::symlink_metadata(path) {
        if !meta.file_type().is_socket() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{} exists and is not a socket", path.display()),
            ));
        }
        if UnixStream::connect(path).is_ok() {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("another port is listening at {}", path.display()),
            ));
        }
        std::fs::remove_file(path)?;
    }

    // Bind under a temporary name, make it owner-only, then move it into
    // place, so the final path never names a socket others could reach.
    let _ = std::fs::remove_file(&temporary);
    let listener = UnixListener::bind(&temporary)?;
    // The new socket belongs to this process's user, so it tells whether the
    // folder does too: someone else's folder lets them replace the socket.
    let owned = std::fs::symlink_metadata(&temporary)
        .map(|socket| socket.uid() == folder.uid())
        .unwrap_or(false);
    if !owned {
        let _ = std::fs::remove_file(&temporary);
        return Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} belongs to another user; put the socket in a folder of your own",
                parent.display()
            ),
        ));
    }
    let placed = std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(0o600))
        .and_then(|()| std::fs::rename(&temporary, path));
    if let Err(error) = placed {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }

    let (sender, receiver) = smol::channel::unbounded();
    let stop = Arc::new(AtomicBool::new(false));
    let accepting = stop.clone();
    std::thread::Builder::new()
        .name("automation-accept".into())
        .spawn(move || {
            for stream in listener.incoming() {
                if accepting.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = stream else { continue };
                let sender = sender.clone();
                let _ = std::thread::Builder::new()
                    .name("automation-connection".into())
                    .spawn(move || serve(stream, sender));
            }
        })?;
    Ok((
        Server {
            path: path.to_path_buf(),
            stop,
        },
        receiver,
    ))
}

#[cfg(not(unix))]
pub(crate) fn bind(_path: &Path) -> io::Result<(Server, smol::channel::Receiver<Incoming>)> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "the automation port needs a Unix socket, which this platform does not offer",
    ))
}

/// Reads requests from one connection until it closes.
#[cfg(unix)]
fn serve(stream: std::os::unix::net::UnixStream, sender: smol::channel::Sender<Incoming>) {
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(stream);
    loop {
        let mut line = String::new();
        match reader.by_ref().take(MAX_LINE).read_line(&mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        if !line.ends_with('\n') && line.len() as u64 >= MAX_LINE {
            let _ = writeln!(writer, "{}", super::request::too_long());
            return;
        }
        if line.trim().is_empty() {
            continue;
        }
        let (reply, answer) = mpsc::channel();
        let incoming = Incoming {
            request: line.trim_end().to_string(),
            reply,
        };
        if sender.send_blocking(incoming).is_err() {
            return;
        }
        let Ok(answer) = answer.recv() else {
            return;
        };
        if writeln!(writer, "{answer}")
            .and_then(|()| writer.flush())
            .is_err()
        {
            return;
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::{fs::PermissionsExt as _, net::UnixStream};

    fn private_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("iu-port-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        dir
    }

    #[test]
    fn the_socket_is_owner_only_and_answers_in_order() {
        let dir = private_dir("order");
        let path = dir.join("port.sock");
        let (server, requests) = bind(&path).unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);

        let answering = std::thread::spawn(move || {
            for _ in 0..2 {
                let incoming = requests.recv_blocking().unwrap();
                incoming
                    .reply
                    .send(format!("echo {}", incoming.request))
                    .unwrap();
            }
        });
        let mut client = UnixStream::connect(&path).unwrap();
        writeln!(client, "first\n\nsecond").unwrap();
        let mut lines = BufReader::new(client).lines();
        assert_eq!(lines.next().unwrap().unwrap(), "echo first");
        assert_eq!(lines.next().unwrap().unwrap(), "echo second");
        answering.join().unwrap();

        drop(server);
        assert!(!path.exists(), "dropping the server removes the socket");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refuses_a_folder_others_can_write_and_a_long_path() {
        let dir = private_dir("refuse");
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o777)).unwrap();
        let error = bind(&dir.join("port.sock")).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);

        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700)).unwrap();
        let long = dir.join("p".repeat(MAX_SOCKET_PATH));
        let error = bind(&long).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        // A path that fits only without its temporary name is refused up
        // front, not by the system's bind.
        let folder = std::fs::canonicalize(&dir).unwrap();
        let room = MAX_SOCKET_PATH - folder.as_os_str().len() - 1;
        let error = bind(&dir.join("s".repeat(room))).map(|_| ());
        assert!(
            error.is_ok(),
            "a name that fills the limit binds: {error:?}"
        );
        let tiny = dir.join("s");
        let tight = format!(".{}.b", std::process::id()).len();
        if folder.as_os_str().len() + 1 + tight > MAX_SOCKET_PATH {
            assert_eq!(
                bind(&tiny).err().unwrap().kind(),
                io::ErrorKind::InvalidInput
            );
        }

        std::fs::write(dir.join("taken"), "not a socket").unwrap();
        let error = bind(&dir.join("taken")).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_live_port_is_not_replaced_and_a_stale_one_is() {
        let dir = private_dir("stale");
        let path = dir.join("port.sock");
        let (server, _requests) = bind(&path).unwrap();
        let error = bind(&path).err().unwrap();
        assert_eq!(error.kind(), io::ErrorKind::AddrInUse);
        drop(server);

        // A socket file left by a process that is gone.
        drop(std::os::unix::net::UnixListener::bind(&path).unwrap());
        let (_server, _requests) = bind(&path).unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }
}
