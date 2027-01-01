//! 剪贴板与“选中的文字”。每次操作单独连接 KWin；写入后由一个线程保持内容，直到别的程序复制了新内容。
//!
//! 选中的文字读主选区（Linux 上选中即写入），不必模拟 Ctrl+C，也就不会动剪贴板、不会在终端里中断程序。
use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::Arc;
use std::time::{Duration, Instant};

use wayland_client::backend::ObjectId;
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry::WlRegistry, wl_seat::WlSeat};
use wayland_client::{delegate_noop, event_created_child, Connection, Dispatch, EventQueue, Proxy, QueueHandle};
use wayland_protocols::ext::data_control::v1::client::{
    ext_data_control_device_v1::{self, ExtDataControlDeviceV1},
    ext_data_control_manager_v1::ExtDataControlManagerV1,
    ext_data_control_offer_v1::{self, ExtDataControlOfferV1},
    ext_data_control_source_v1::{self, ExtDataControlSourceV1},
};

/// 源程序不理会时不能一直等；内容太大也不值得为一次粘贴搬运。
const READ_TIMEOUT: Duration = Duration::from_millis(500);
pub(crate) const MAX_BYTES: usize = 8 << 20;
const TEXT_TYPES: [&str; 5] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain", "STRING", "TEXT"];
/// Klipper 看到它就不把这次内容记入历史。
const PRIVATE: &str = "x-kde-passwordManagerHint";

/// Klipper 在来源程序关闭后补回内容（剪贴板或选中的文字）时带的标记：只在为空时生效。原样还原会被 KWin 拒绝。
const ONLY_IF_EMPTY: &str = "application/x-kde-onlyReplaceEmpty";

/// 格式与内容。
type Contents = Vec<(String, Vec<u8>)>;

#[derive(Default)]
struct State {
    offers: HashMap<ObjectId, Vec<String>>,
    clipboard: Option<ExtDataControlOfferV1>,
    primary: Option<ExtDataControlOfferV1>,
    contents: Contents,
    cancelled: bool,
}

impl State {
    /// 旧内容已被替换；持有剪贴板期间会一直收到新的，不销毁就越积越多。
    fn forget(&mut self, offer: Option<ExtDataControlOfferV1>) {
        if let Some(offer) = offer {
            self.offers.remove(&offer.id());
            offer.destroy();
        }
    }
}

struct Session {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
    manager: ExtDataControlManagerV1,
    device: ExtDataControlDeviceV1,
}

impl Session {
    fn open() -> io::Result<Self> {
        let connection = Connection::connect_to_env().map_err(io::Error::other)?;
        let (globals, mut queue) = registry_queue_init::<State>(&connection).map_err(io::Error::other)?;
        let handle = queue.handle();
        let seat: WlSeat = globals.bind(&handle, 1..=1, ()).map_err(io::Error::other)?;
        let manager: ExtDataControlManagerV1 = globals.bind(&handle, 1..=1, ()).map_err(io::Error::other)?;
        let device = manager.get_data_device(&seat, &handle, ());
        let mut state = State::default();
        queue.roundtrip(&mut state).map_err(io::Error::other)?;
        Ok(Self { connection, queue, state, manager, device })
    }

    fn types(&self, offer: &ExtDataControlOfferV1) -> &[String] {
        self.state.offers.get(&offer.id()).map_or(&[], Vec::as_slice)
    }

    fn receive(&self, offer: &ExtDataControlOfferV1, mime: &str) -> io::Result<Vec<u8>> {
        let (read, write) = pipe()?;
        offer.receive(mime.into(), write.as_fd());
        self.connection.flush().map_err(io::Error::other)?;
        drop(write);
        read_all(read)
    }

    fn text(&self, offer: Option<&ExtDataControlOfferV1>) -> Option<String> {
        let offer = offer?;
        let mime = TEXT_TYPES.into_iter().find(|t| self.types(offer).iter().any(|o| o == t))?;
        let bytes = self.receive(offer, mime).map_err(|e| crate::log!("读取剪贴板失败: {e}")).ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned()).filter(|t| !t.is_empty())
    }
}

fn pipe() -> io::Result<(OwnedFd, OwnedFd)> {
    use std::os::fd::FromRawFd;
    let mut fds = [0; 2];
    // 安全：数组长度为 2；成功后两个描述符归 OwnedFd 所有。
    unsafe {
        if libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok((OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])))
    }
}

fn read_all(fd: OwnedFd) -> io::Result<Vec<u8>> {
    let deadline = Instant::now() + READ_TIMEOUT;
    let mut file = std::fs::File::from(fd);
    let mut out = Vec::new();
    let mut chunk = [0u8; 64 << 10];
    loop {
        let left = deadline.saturating_duration_since(Instant::now()).as_millis() as i32;
        let mut poll = libc::pollfd { fd: file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // 安全：只传一个有效的 pollfd。
        if unsafe { libc::poll(&mut poll, 1, left) } <= 0 {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let n = file.read(&mut chunk)?;
        if n == 0 {
            return Ok(out);
        }
        out.extend_from_slice(&chunk[..n]);
        if out.len() > MAX_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "clipboard is too large"));
        }
    }
}

/// 当前选中的文字；没有选中或程序不提供时为 None。
pub fn selected_text() -> Option<String> {
    let session = Session::open().map_err(|e| crate::log!("无法读取选中的文字: {e}")).ok()?;
    // Klipper 补回的是历史里的旧内容，屏幕上并没有选中它
    let selected = session.state.primary.as_ref().filter(|o| !session.types(o).iter().any(|t| t == ONLY_IF_EMPTY));
    session.text(selected)
}

pub fn text() -> Option<String> {
    let session = Session::open().map_err(|e| crate::log!("无法读取剪贴板: {e}")).ok()?;
    session.text(session.state.clipboard.as_ref())
}

pub fn set_png(data: Vec<u8>) -> io::Result<()> {
    hold(vec![("image/png".to_owned(), data)]).map(drop)
}

pub fn set_text(text: &str) -> io::Result<()> {
    hold(text_contents(text)).map(drop)
}

fn text_contents(text: &str) -> Contents {
    TEXT_TYPES.iter().take(3).map(|t| (t.to_string(), text.as_bytes().to_vec())).collect()
}

/// 这种格式无法保证原样还原：图片等由源程序按需生成，存下来的可能不全。
fn restorable(mime: &str) -> bool {
    !["image/", "audio/", "video/", "application/x-qt-image"].iter().any(|p| mime.starts_with(p))
}

/// 临时借用剪贴板：放入文字，执行 `paste`，再还原。
/// 原内容不能保证还原时返回 `Ok(false)`，不动剪贴板。
pub fn borrow(text: &str, paste: impl FnOnce()) -> io::Result<bool> {
    let Some(backup) = begin_paste(text, || true)? else { return Ok(false) };
    paste();
    backup.restore()?;
    Ok(true)
}

/// 由常驻进程持有，脚本即使被强制结束也能还原。
pub(crate) struct Backup {
    saved: Contents,
    replaced: Arc<AtomicBool>,
    marker: String,
}

impl Backup {
    pub(crate) fn restore(self) -> io::Result<()> {
        let session = Session::open()?;
        let ours = session.state.clipboard.as_ref().is_some_and(|offer| session.types(offer).contains(&self.marker));
        if ours && !self.replaced.load(Ordering::Acquire) {
            if self.saved.is_empty() {
                clear()?;
            } else {
                hold(self.saved)?;
            }
        }
        Ok(())
    }
}

pub(crate) fn begin_paste(text: &str, valid: impl Fn() -> bool) -> io::Result<Option<Backup>> {
    let session = Session::open()?;
    let mut saved = Contents::new();
    if let Some(offer) = &session.state.clipboard {
        let types = session.types(offer).to_vec();
        if !types.iter().all(|t| restorable(t)) {
            return Ok(None);
        }
        for mime in types.into_iter().filter(|t| t != ONLY_IF_EMPTY) {
            if !valid() { return Ok(None); }
            match session.receive(offer, &mime) {
                // 声明了格式却给不出内容，还原后就是空的
                Ok(bytes) if !bytes.is_empty() && saved.iter().map(|(_, b)| b.len()).sum::<usize>() + bytes.len() <= MAX_BYTES => saved.push((mime, bytes)),
                _ => return Ok(None),
            }
        }
    }
    drop(session);
    let mut contents = text_contents(text);
    contents.push((PRIVATE.into(), b"secret".to_vec()));
    // 不能只看后台线程的 cancelled；它可能还没读到另一个程序的复制事件。
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let marker = format!("application/x-mousetroke-paste-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
    contents.push((marker.clone(), vec![1]));
    if !valid() {
        return Ok(None);
    }
    let replaced = hold(contents)?;
    Ok(Some(Backup { saved, replaced, marker }))
}


fn clear() -> io::Result<()> {
    let mut session = Session::open()?;
    session.device.set_selection(None);
    session.queue.roundtrip(&mut session.state).map_err(io::Error::other)?;
    Ok(())
}

/// 写入剪贴板并由后台线程保持；返回的标记在内容被别的程序替换后变为 true。
fn hold(contents: Contents) -> io::Result<Arc<AtomicBool>> {
    let replaced = Arc::new(AtomicBool::new(false));
    let (ready, started) = sync_channel(1);
    let flag = replaced.clone();
    std::thread::Builder::new().name("clipboard".into()).spawn(move || {
        let mut session = match Session::open() {
            Ok(session) => session,
            Err(e) => return drop(ready.send(Err(e))),
        };
        let source = session.manager.create_data_source(&session.queue.handle(), ());
        for (mime, _) in &contents {
            source.offer(mime.clone());
        }
        session.state.contents = contents;
        session.device.set_selection(Some(&source));
        let set = session.queue.roundtrip(&mut session.state).map(drop).map_err(io::Error::other);
        let failed = set.is_err();
        let _ = ready.send(set);
        while !failed && !session.state.cancelled && session.queue.blocking_dispatch(&mut session.state).is_ok() {}
        flag.store(true, Ordering::Release);
    })?;
    started.recv().map_err(io::Error::other)??;
    Ok(replaced)
}

impl Dispatch<ExtDataControlDeviceV1, ()> for State {
    fn event(state: &mut Self, _: &ExtDataControlDeviceV1, event: ext_data_control_device_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        use ext_data_control_device_v1::Event;
        match event {
            Event::DataOffer { id } => drop(state.offers.insert(id.id(), Vec::new())),
            Event::Selection { id } => {
                let old = std::mem::replace(&mut state.clipboard, id);
                state.forget(old);
            }
            Event::PrimarySelection { id } => {
                let old = std::mem::replace(&mut state.primary, id);
                state.forget(old);
            }
            _ => {}
        }
    }
    event_created_child!(State, ExtDataControlDeviceV1, [ext_data_control_device_v1::EVT_DATA_OFFER_OPCODE => (ExtDataControlOfferV1, ())]);
}

impl Dispatch<ExtDataControlOfferV1, ()> for State {
    fn event(state: &mut Self, offer: &ExtDataControlOfferV1, event: ext_data_control_offer_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        if let ext_data_control_offer_v1::Event::Offer { mime_type } = event {
            state.offers.entry(offer.id()).or_default().push(mime_type);
        }
    }
}

impl Dispatch<ExtDataControlSourceV1, ()> for State {
    fn event(state: &mut Self, _: &ExtDataControlSourceV1, event: ext_data_control_source_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {
        match event {
            ext_data_control_source_v1::Event::Send { mime_type, fd } => {
                if let Some((_, bytes)) = state.contents.iter().find(|(t, _)| *t == mime_type) {
                    // 对方不读了就算了
                    let _ = std::fs::File::from(fd).write_all(bytes);
                }
            }
            ext_data_control_source_v1::Event::Cancelled => state.cancelled = true,
            _ => {}
        }
    }
}

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &WlRegistry, _: wayland_client::protocol::wl_registry::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}
delegate_noop!(State: ignore WlSeat);
delegate_noop!(State: ExtDataControlManagerV1);
