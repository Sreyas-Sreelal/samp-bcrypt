use bcrypt::{hash, verify};
use log::error;
use samp::amx::AmxIdent;
use std::sync::mpsc::Sender;
#[derive(Debug)]
pub enum ArgumentTypes {
    Primitive(i32),
    String(Vec<u8>),
}
pub type VerifyParams = (AmxIdent, i32, String, bool, Vec<ArgumentTypes>);
pub type HashParams = (AmxIdent, i32, String, String, Vec<ArgumentTypes>);
pub fn hash_verify(
    verify_sender: Option<Sender<VerifyParams>>,
    amx: AmxIdent,
    playerid: i32,
    input: String,
    hash: String,
    callback: String,
    optional_args: Vec<ArgumentTypes>,
) {
    match verify(&input, &hash) {
        Ok(success) => {
            let _ = verify_sender.as_ref().unwrap().send((
                amx,
                playerid,
                callback,
                success,
                optional_args,
            ));
        }
        Err(err) => {
            error!("{} => {:?}", callback, err);
        }
    }
}

pub fn hash_start(
    hash_sender: Option<Sender<HashParams>>,
    amx: AmxIdent,
    playerid: i32,
    input: String,
    callback: String,
    cost: u32,
    optional_args: Vec<ArgumentTypes>,
) {
    match hash(&input, cost) {
        Ok(hashed) => {
            let _ = hash_sender.as_ref().unwrap().send((
                amx,
                playerid,
                callback,
                hashed,
                optional_args,
            ));
        }
        Err(err) => {
            error!("{} => {:?}", callback, err);
        }
    }
}
