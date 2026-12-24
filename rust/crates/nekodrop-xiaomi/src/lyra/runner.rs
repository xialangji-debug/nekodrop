// SPDX-License-Identifier: GPL-2.0-only
use super::*;
use mdns_sd::{IfKind, ServiceDaemon, ServiceEvent};
use nekodrop_plugin_sdk::PluginLaunchOptions;
use public::{Mode, Pending};
use session::Session;
use std::{collections::HashMap, net::IpAddr, sync::Mutex};
use tokio::task::JoinSet;
use transfer::Job;

fn app_data(s: &str) -> Option<(String, u16, bool)> {
    let data = B64.decode(s.trim()).ok()?;
    if data.len() < 7 || matches!(data[2], 4 | 14 | 21) {
        return None;
    }
    let mut start = 7;
    if data.len() >= 9 && data[1] == 0x41 {
        start = 9
    } else {
        for (i, width) in [2, 2, 3].iter().enumerate() {
            if data[1] & (1 << i) != 0 {
                start += width
            }
        }
    }
    let mut b = data.get(start..)?;
    let mut name = String::new();
    let mut port = 0;
    let mut share = false;
    while b.len() >= 2 {
        let k = b[0];
        let n = b[1] as usize;
        let val = b.get(2..n + 2)?;
        match k {
            1 if (1..=4).contains(&n) => {
                share = val.last().is_some_and(|b| (*b & 0x80) != 0);
            }
            2 => name = String::from_utf8_lossy(val).to_string(),
            10 if n >= 3 && val[0] & 1 != 0 => port = u16::from_be_bytes([val[1], val[2]]),
            _ => {}
        }
        b = &b[n + 2..]
    }
    (port != 0).then_some((name, port, share))
}
type Seen = (SocketAddrV4, String, bool, u16);
fn scan(local: Ipv4Addr, prefix: u8, seen: mpsc::Sender<Seen>) -> Result<()> {
    let mdns = ServiceDaemon::new()?;
    let result = browse(&mdns, local, prefix, seen);
    // Release the old daemon even if browse/stop_browse failed mid-cycle.
    let _ = mdns.shutdown();
    result
}

fn browse(mdns: &ServiceDaemon, local: Ipv4Addr, prefix: u8, seen: mpsc::Sender<Seen>) -> Result<()> {
    let mask = u32::MAX
        .checked_shl(32 - prefix.min(32) as u32)
        .unwrap_or(0);
    mdns.disable_interface(IfKind::All)?;
    mdns.enable_interface(IpAddr::V4(local))?;
    let kinds = ["_lyra-mdns._udp.local.", "_mi-connect._udp.local."];
    while !seen.is_closed() {
        let streams = [mdns.browse(kinds[0])?, mdns.browse(kinds[1])?];
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(15) && !seen.is_closed() {
            for rx in &streams {
                let info = match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(ServiceEvent::ServiceResolved(info)) => info,
                    // A closed channel returns immediately on every receive.
                    // Leave this cycle so scan can shut down and back off.
                    Err(_) if rx.is_disconnected() => return Err("Lyra mDNS browse closed".into()),
                    Ok(_) | Err(_) => continue,
                };
                let Some((name, port, share)) =
                    info.get_property_val_str("AppData").and_then(app_data)
                else {
                    continue;
                };
                let medium = info
                    .get_property_val_str("MediumType")
                    .and_then(|v| v.trim().parse::<u16>().ok())
                    .filter(|v| matches!(v, 128 | 256))
                    .unwrap_or(128);
                for ip in info.get_addresses_v4() {
                    if ip == local
                        || ip.is_loopback()
                        || ip.is_unspecified()
                        || ip.is_multicast()
                        || ip.is_broadcast()
                        || (u32::from(ip) ^ u32::from(local)) & mask != 0
                    {
                        continue;
                    }
                    let _ = seen.try_send((
                        SocketAddrV4::new(ip, port),
                        if name.is_empty() {
                            ip.to_string()
                        } else {
                            name.clone()
                        },
                        share,
                        medium,
                    ));
                }
            }
        }
        for k in kinds {
            mdns.stop_browse(k)?
        }
    }
    Ok(())
}
fn load(rx: bool) -> Result<Account> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA missing")?)
        .join("nekodrop");
    if rx && root.join("xiaomi-account-receive/device.json").is_file() {
        let a = Account::load(root.join("xiaomi-account-receive"))?;
        ensure(a.kind == 21, "invalid receiver identity")?;
        return Ok(a);
    }
    let a = Account::load(root.join("xiaomi-account"))?;
    ensure(!rx || a.kind == 21, "register receive identity first")?;
    Ok(a)
}
const SETUP: Duration = Duration::from_secs(55);
async fn transmit(job: Job, endpoint: SocketAddrV4, paths: Vec<PathBuf>) -> Result<&'static str> {
    let mut s = timeout(
        SETUP,
        Session::connect(load(false)?, job.local, endpoint, &job.name, false),
    )
    .await??;
    let media = timeout(SETUP, s.outbound()).await??;
    tokio::select! {r=job.send(media,paths)=>r,r=s.maintain()=>{r?;Err("Lyra ended".into())}}
}
async fn listen(
    job: &Job,
    ep: SocketAddrV4,
    account: Account,
    name: String,
    answer: watch::Receiver<Option<bool>>,
) -> Result<()> {
    let mut s = timeout(SETUP, Session::connect(account, job.local, ep, &name, true)).await??;
    let media = s.inbound().await?;
    emit(json!({"event":"busy","id":job.id,"on":true}));
    let result = tokio::select! {r=job.receive(media,answer)=>r,r=s.maintain()=>r.and_then(|_|Err("Lyra closed".into()))};
    match result {
        Ok(names) => emit(json!({"event":"stored","id":job.id,"folder":job.folder,"names":names})),
        Err(e) => emit(json!({"event":"lost","id":job.id,"reason":e.to_string()})),
    }
    Ok(())
}
struct Peer {
    ep: SocketAddrV4,
    name: String,
    medium: u16,
    seen: Option<Instant>,
    retry: Instant,
    began: Instant,
    waiting: bool,
}
impl Peer {
    // A same-account offer may arrive over an authenticated receiver after
    // mDNS has expired. Keep this endpoint for one normal discovery interval
    // after an answered offer, not after a failed connect or a cancellation.
    fn receiver_finished(&mut self, now: Instant, answered: bool) -> bool {
        self.waiting = false;
        self.retry = if answered || now.duration_since(self.began) > Duration::from_secs(10) {
            now
        } else {
            now + Duration::from_secs(15)
        };
        answered && self.seen.replace(now).is_none()
    }

    // Expire the radar entry once, not the live receiver. A later mDNS
    // announcement must reuse that receiver rather than starting a second one.
    fn expire(&mut self, now: Instant) -> bool {
        if self
            .seen
            .is_some_and(|t| now.duration_since(t) > Duration::from_secs(65))
        {
            self.seen = None;
            return true;
        }
        false
    }
}
pub async fn run(opts: PluginLaunchOptions) -> Result<()> {
    let local: Ipv4Addr = opts.address.parse()?;
    let mode = opts
        .extra_args
        .windows(2)
        .find(|w| w[0] == "--xiaomi-mode")
        .map(|w| Mode::parse(&w[1]))
        .unwrap_or(Mode::Account);
    let (seen, mut updates) = mpsc::channel(64);
    let prefix = opts.prefix;
    std::thread::spawn(move || {
        while !seen.is_closed() {
            match scan(local, prefix, seen.clone()) {
                Ok(()) => break,
                Err(e) => eprintln!("Lyra mDNS: {e}; retrying in 5 s"),
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    });
    let (input, mut commands) = mpsc::channel(32);
    std::thread::spawn(move || {
        use std::io::BufRead;
        for line in std::io::stdin()
            .lock()
            .lines()
            .map_while(std::result::Result::ok)
        {
            if let Ok(v) = serde_json::from_str::<Value>(&line) {
                if input.blocking_send(v).is_err() {
                    break;
                }
            }
        }
    });
    let mut peers = HashMap::<String, Peer>::new();
    let jobs = Arc::new(Mutex::new(HashMap::<String, Pending>::new()));
    let public_listener = if mode == Mode::Everyone {
        let jobs = jobs.clone();
        let name = opts.device_name.clone();
        let folder: PathBuf = opts.save_folder.clone().into();
        let (stop, mut stop_rx) = watch::channel(false);
        let task = tokio::spawn(async move {
            loop {
                if *stop_rx.borrow() {
                    break;
                }
                if let Err(e) = public::listen(
                    local,
                    prefix,
                    name.clone(),
                    folder.clone(),
                    jobs.clone(),
                    stop_rx.clone(),
                )
                .await
                {
                    eprintln!("Lyra public listener: {e}");
                }
                if *stop_rx.borrow() {
                    break;
                }
                tokio::select! {
                    _ = sleep(Duration::from_secs(1)) => {}
                    _ = stop_rx.changed() => break,
                }
            }
        });
        Some((stop, task))
    } else {
        None
    };
    let mut tasks = JoinSet::<(String, String, bool)>::new();
    let mut tick = tokio::time::interval(Duration::from_secs(5));
    loop {
        tokio::select! {
           Some((ep,name,shared,medium))=updates.recv()=>{
               if mode == Mode::Everyone && !shared {
                   continue;
               }
               let id=format!("mlx:{ep}");
               if peers.len()>=64&&!peers.contains_key(&id){continue}
               emit(json!({"event":"peer","protocol":"xiaomi-lyra","id":id,"name":name,"model":"Xiaomi HyperOS","address":ep.ip()}));
               let p=peers.entry(id).or_insert_with(||Peer{ep,name:name.clone(),medium,seen:None,retry:Instant::now(),began:Instant::now(),waiting:false});
               p.seen=Some(Instant::now());p.name=name;p.medium=medium;
           },
           Some(task)=tasks.join_next()=>{
               let (id,peer,answered)=task?;
               jobs.lock().unwrap().remove(&id);
               if let Some(p)=peers.get_mut(&peer){
                   if p.receiver_finished(Instant::now(),answered) {
                       emit(json!({"event":"peer","protocol":"xiaomi-lyra","id":peer,"name":p.name,
                                   "model":"Xiaomi HyperOS","address":p.ep.ip()}));
                   }
               }
           },
           _=tick.tick()=>{
               peers.retain(|id,p|{
                   if p.expire(Instant::now()) { emit(json!({"event":"peer_gone","id":id})); }
                   p.seen.is_some() || p.waiting
               });
               if mode == Mode::Account {
               for (peer,p) in &mut peers{
                   if p.waiting||p.retry>Instant::now()||tasks.len()>=12{continue}
                   let Ok(account)=load(true) else{break};
                   p.waiting=true;p.began=Instant::now();
                   let id=format!("xlyra:{}",uuid::Uuid::new_v4());
                   let job=Job{id:id.clone(),local,peer:*p.ep.ip(),name:p.name.clone(),folder:opts.save_folder.clone().into()};
                   let (answer,decision)=watch::channel(None);let (cancel,mut stop)=watch::channel(false);
                   jobs.lock().unwrap().insert(id.clone(),Pending{answer,cancel,incoming:true});
                   let ep=p.ep;let name=opts.device_name.clone();let peer=peer.clone();
                   tasks.spawn(async move{
                       let outcome=decision.clone();
                       let answered=tokio::select!{
                           r=listen(&job,ep,account,name,decision)=>match r {
                               Ok(())=>outcome.borrow().is_some(),
                               Err(e)=>{eprintln!("Lyra receiver {ep}: {e}");false}
                           },
                           _=stop.changed()=>{
                               emit(json!({"event":"lost","id":id,"reason":"cancelled"}));
                               false
                           }
                       };
                       emit(json!({"event":"busy","id":id,"on":false}));
                       (id,peer,answered)
                   });
               }
               }
           },
           command=commands.recv()=>{
               let Some(v)=command else{break};
               let id=v["id"].as_str().unwrap_or_default().to_owned();
               match v["do"].as_str().unwrap_or_default(){
            "buffers" => emit(nekodrop_transfer::tuning::command("xiaomi-lyra", &v)),
                   "quit"=>break,
                   "answer"=>{
                       let pending=jobs.lock().unwrap();
                       if let Some(job)=pending.get(&id){job.answer.send_if_modified(|state|{if state.is_some(){false}else{*state=Some(v["accept"]==true);true}});}
                   },
                   "cancel"=>{
                       let pending=jobs.lock().unwrap();
                       if let Some(job)=pending.get(&id){let _=job.cancel.send(true);}
                   },
                   "send"=>{
                       let paths=serde_json::from_value::<Vec<PathBuf>>(v["files"].clone()).unwrap_or_default();
                       let peer=peers.get(v["peer"].as_str().unwrap_or_default());
                       let mut available=jobs.lock().unwrap();
                       let Some(p)=peer.filter(|p|p.seen.is_some()&&!paths.is_empty()&&!available.contains_key(&id)&&tasks.len()<24) else{
                           emit(json!({"event":"send","id":id,"state":"failed","reason":"Lyra peer or files unavailable"}));continue
                       };
                       let ep=p.ep;let medium=p.medium;let job=Job{id:id.clone(),local,peer:*ep.ip(),name:opts.device_name.clone(),folder:PathBuf::new()};
                       let (cancel,mut stop)=watch::channel(false);
                       available.insert(id.clone(),Pending{cancel,answer:watch::channel(None).0,incoming:false});
                       drop(available);
                       tasks.spawn(async move{
                           emit(json!({"event":"send","id":id,"state":"asking"}));
                           let result: Result<&'static str>=tokio::select!{
                               r=async {
                                   match mode {
                                       Mode::Everyone => public::transmit(job,ep,paths,medium).await,
                                       Mode::Account => transmit(job,ep,paths).await,
                                   }
                               } => r,
                               _=stop.changed()=>Ok("cancelled")
                           };
                           match result{
                               Ok(state)=>emit(json!({"event":"send","id":id,"state":state})),
                               Err(e)=>emit(json!({"event":"send","id":id,"state":"failed","reason":e.to_string()}))
                           }
                           (id,String::new(),false)
                       });
                   },
                   _=>{}
               }
           }
        }
    }
    if let Some((stop, task)) = public_listener {
        let _ = stop.send(true);
        let _ = task.await;
    }
    tasks.shutdown().await;
    let lost: Vec<String> = jobs
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, job)| job.incoming)
        .map(|(id, _)| id.clone())
        .collect();
    for id in lost {
        emit(json!({"event":"lost","id":id,"reason":"worker stopped"}));
    }
    jobs.lock().unwrap().clear();
    Ok(())
}
#[test]
fn answered_account_offer_refreshes_an_expired_peer_only_once() {
    let now = Instant::now();
    let mut p = Peer {
        ep: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1234),
        name: String::new(),
        medium: 128,
        seen: Some(now),
        retry: now,
        began: now,
        waiting: true,
    };
    let later = now + Duration::from_secs(80);
    assert!(p.expire(later));
    assert!(p.receiver_finished(later, true));
    assert!(!p.waiting && p.retry == later);
    assert!(!p.expire(later + Duration::from_secs(65)));
    assert!(p.expire(later + Duration::from_secs(66)));
    assert!(!p.receiver_finished(later + Duration::from_secs(67), false));
    assert!(p.seen.is_none());
}

#[test]
fn a_missed_advertisement_keeps_the_receiver() {
    let now = Instant::now();
    let mut peer = Peer {
        ep: SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1234),
        name: String::new(),
        medium: 128,
        seen: Some(now),
        retry: now,
        began: now,
        waiting: true,
    };
    assert!(!peer.expire(now + Duration::from_secs(65)));
    let later = now + Duration::from_secs(66);
    assert!(peer.expire(later));
    assert!(peer.waiting && peer.seen.is_none());
    assert!(!peer.expire(later));
    peer.seen = Some(later);
    assert!(peer.waiting && !peer.expire(later));
}

#[test]
fn advertisement() {
    let data="AkEBU4pAH7A2AAnZP7cFBwEHFiAKAwGl5gECASAjACMCu/8CHnVzZXItMDAwNDLnmoRYaWFvbWkgMTcgUHJvIE1heCYAJgUEIOC5XA==";
    assert_eq!(
        app_data(data).map(|(name, port, _)| (name, port)),
        Some(("user-00042的Xiaomi 17 Pro Max".into(), 42470))
    );
    assert!(app_data(&data[..42]).is_none())
}

#[test]
fn public_advertisement_is_discoverable() {
    let mut ad = public::advertisement([1, 2, 3, 4], 5000, "Neko PC");
    // The PC's own advertisement uses device type 21; phones use 1/2.
    ad[2] = 1;
    assert_eq!(
        app_data(&B64.encode(ad)),
        Some(("Neko PC".into(), 5000, true))
    );
}
