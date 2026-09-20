use crate::internals::{ArgumentTypes, HashParams, VerifyParams};
use log::{error, info};
use samp::amx::AmxIdent;
use samp::plugin::SampPlugin;
use samp::prelude::*;
use std::collections::LinkedList;
use std::sync::mpsc::{channel, Receiver, Sender};
use threadpool::ThreadPool;

pub struct SampBcrypt {
    pub hashes: LinkedList<String>,
    pub pool: ThreadPool,
    pub hash_sender: Option<Sender<HashParams>>,
    pub hash_receiver: Option<Receiver<HashParams>>,
    pub verify_sender: Option<Sender<VerifyParams>>,
    pub verify_receiver: Option<Receiver<VerifyParams>>,
}

impl SampPlugin for SampBcrypt {
    fn on_load(&mut self) {
        info!("Version: 0.4.2");
        let (verify_sender, verify_receiver) = channel();
        self.verify_sender = Some(verify_sender);
        self.verify_receiver = Some(verify_receiver);

        let (hash_sender, hash_receiver) = channel();
        self.hash_sender = Some(hash_sender);
        self.hash_receiver = Some(hash_receiver);
    }

    fn process_tick(&mut self) {
        for (ident, playerid, callback, hashed, optional_args) in
            self.hash_receiver.as_ref().unwrap().try_iter()
        {
            if let Some(amx) = caller(ident, &callback) {
                self.hashes.push_front(hashed);
                execute(amx, &callback, &optional_args, &[playerid]);
            }
        }

        for (ident, playerid, callback, success, optional_args) in
            self.verify_receiver.as_ref().unwrap().try_iter()
        {
            if let Some(amx) = caller(ident, &callback) {
                execute(amx, &callback, &optional_args, &[success as i32, playerid]);
            }
        }

        self.hashes.clear();
    }
}

// The callback runs in the AMX that called the native, nowhere else.
//
// Iterating over every loaded AMX and taking the first one where find_public
// and exec succeed (what this did before) breaks with sampgdk-based plugins
// such as the streamer: sampgdk hooks amx_FindPublic on the gamemode AMX and
// returns a fake index for *any* unknown public, and its amx_Exec hook then
// swallows the call. If the gamemode ended up before the calling filterscript
// in the list - which is exactly what happens after `reloadfs`, since the
// script is re-added at the end - the callback silently went nowhere.
//
// The lookup happens at delivery time, so a script unloaded while the job was
// still running just gets its result dropped.
fn caller<'a>(ident: AmxIdent, callback: &str) -> Option<&'a Amx> {
    let amx = samp::amx::get(ident);
    if amx.is_none() {
        error!(
            "*Cannot execute callback {:?}: the script that called the native is unloaded",
            callback
        );
    }
    amx
}

// Resolve the public before pushing anything, so a missing callback doesn't
// leave arguments behind on the AMX stack.
fn execute(amx: &Amx, callback: &str, optional_args: &[ArgumentTypes], trailing: &[i32]) {
    let index = match amx.find_public(callback) {
        Ok(index) => index,
        Err(err) => {
            error!("*Cannot execute callback {:?}: {}", callback, err);
            return;
        }
    };

    let allocator = amx.allocator();

    for param in optional_args.iter().rev() {
        let pushed = match param {
            ArgumentTypes::Primitive(x) => amx.push(x),
            ArgumentTypes::String(data) => match allocator.allot_buffer(data.len() + 1) {
                Ok(buf) => amx.push(unsafe { AmxString::new(buf, data) }),
                Err(err) => Err(err),
            },
        };
        if let Err(err) = pushed {
            error!("*Cannot execute callback {:?}: {}", callback, err);
            return;
        }
    }

    for value in trailing {
        if let Err(err) = amx.push(*value) {
            error!("*Cannot execute callback {:?}: {}", callback, err);
            return;
        }
    }

    if let Err(err) = amx.exec(index) {
        error!("*Cannot execute callback {:?}: {}", callback, err);
    }
}
