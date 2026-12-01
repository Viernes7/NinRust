use ninrust_core::SystemKind;

use super::proto::*;

fn announce() -> Announce {
    Announce {
        party: "Room".into(),
        has_password: true,
        system: SystemKind::Nes,
        rom_crc: 0xDEADBEEF,
        rom_len: 40976,
        players: 1,
        max_players: 2,
        tcp_port: 7001,
        app_version: APP_VERSION.into(),
    }
}

fn samples() -> Vec<Message> {
    vec![
        Message::Announce(announce()),
        Message::Hello(Hello {
            name: "Ana".into(),
            rom_crc: 1,
            rom_len: 2,
            app_version: "0.1.0".into(),
        }),
        Message::Challenge(Challenge {
            salt: [1; 16],
            nonce: [2; 16],
        }),
        Message::Proof { mac: [9; 32] },
        Message::Welcome {
            seat: 1,
            delay: 3,
            players: 2,
        },
        Message::Reject {
            reason: RejectReason::Password,
        },
        Message::StateBlob(StateBlob {
            frame: 7,
            state: vec![1, 2, 3],
            sram: Some(vec![4]),
        }),
        Message::StateBlob(StateBlob {
            frame: 8,
            state: vec![],
            sram: None,
        }),
        Message::StateChunk(StateChunk {
            index: 1,
            total: 3,
            data: vec![5; 10],
        }),
        Message::InputPacket {
            seat: 1,
            first_frame: 99,
            masks: vec![1, 2, 3, 4, 5, 6, 7, 8],
        },
        Message::CrcReport { frame: 10, crc: 11 },
        Message::Control(ControlKind::Resync),
        Message::Bye,
    ]
}

#[test]
fn every_message_round_trips() {
    for m in samples() {
        assert_eq!(Message::decode(&m.encode()), Ok(m));
    }
}

#[test]
fn truncated_prefixes_never_panic() {
    for m in samples() {
        let bytes = m.encode();
        for n in 0..bytes.len() {
            assert!(Message::decode(&bytes[..n]).is_err(), "prefix {n} of {m:?}");
        }
    }
}

#[test]
fn corrupted_bytes_never_panic() {
    for m in samples() {
        let bytes = m.encode();
        for i in 0..bytes.len() {
            for v in [0u8, 1, 0x7F, 0xFF] {
                let mut b = bytes.clone();
                b[i] = v;
                let _ = Message::decode(&b);
            }
        }
    }
}

#[test]
fn header_errors() {
    let mut b = Message::Bye.encode();
    b[0] = b'X';
    assert_eq!(Message::decode(&b), Err(ProtoError::BadMagic));
    let mut b = Message::Bye.encode();
    b[4] = 99;
    assert_eq!(Message::decode(&b), Err(ProtoError::Version(99)));
    let mut b = Message::Bye.encode();
    b[6] = 200;
    assert_eq!(Message::decode(&b), Err(ProtoError::UnknownKind(200)));
    let mut b = Message::Bye.encode();
    b[7..11].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(Message::decode(&b), Err(ProtoError::TooLarge));
    let mut b = Message::Bye.encode();
    b.push(0);
    assert_eq!(Message::decode(&b), Err(ProtoError::Trailing));
}

#[test]
fn input_packet_limits() {
    let mut m = Message::InputPacket {
        seat: 0,
        first_frame: 0,
        masks: vec![],
    };
    assert!(Message::decode(&m.encode()).is_err());
    m = Message::InputPacket {
        seat: 9,
        first_frame: 0,
        masks: vec![1],
    };
    assert!(Message::decode(&m.encode()).is_err());
}

#[test]
fn peek_len_reports_total() {
    let b = Message::Bye.encode();
    assert_eq!(Message::peek_len(&b[..5]), Ok(None));
    assert_eq!(Message::peek_len(&b), Ok(Some(b.len())));
}

#[test]
fn large_state_is_chunked_and_reassembled() {
    let blob = StateBlob {
        frame: 5,
        state: (0..200_000u32).map(|i| (i % 251) as u8).collect(),
        sram: Some(vec![7; 8192]),
    };
    let parts = split_state(&blob);
    assert!(parts.len() > 1);
    let mut asm = StateAssembler::new();
    let mut out = None;
    for p in parts {
        let wire = Message::decode(&p.encode()).expect("decode");
        let Message::StateChunk(c) = wire else {
            panic!("expected chunk")
        };
        out = asm.push(c).expect("push");
    }
    assert_eq!(out, Some(blob));
    let small = StateBlob {
        frame: 1,
        state: vec![1; 10],
        sram: None,
    };
    assert_eq!(split_state(&small).len(), 1);
}

#[test]
fn assembler_rejects_out_of_order() {
    let mut asm = StateAssembler::new();
    let c = StateChunk {
        index: 1,
        total: 2,
        data: vec![],
    };
    assert!(asm.push(c).is_err());
}

#[test]
fn app_version_check() {
    assert_eq!(check_app_version(APP_VERSION), Ok(()));
    assert_eq!(
        check_app_version("0.0.0-other"),
        Err(RejectReason::AppVersion)
    );
}

#[test]
fn system_codes_round_trip() {
    for k in SystemKind::ALL {
        assert_eq!(system_from_code(system_code(k)), Some(k));
    }
    assert_eq!(system_from_code(200), None);
}
