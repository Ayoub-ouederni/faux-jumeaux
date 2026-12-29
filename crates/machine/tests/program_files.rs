//! What is a program file, and what is not.

mod common;

use common::{image_file, open_image, zeroed_memory, Random};
use faux_jumeaux_machine::{BadImage, Image, HEADER_LEN, MAX_CODE, MIN_STACK, PAGE_SIZE, RAM_PAGES, RAM_SIZE};

/// Parses a header, for a file as long as it says unless `more` is not 0.
fn parse(code: u32, data_addr: u32, data: u32, more: i64) -> Result<Image, BadImage> {
    let header = image_file(&[], data_addr, &[]);
    let mut header: [u8; HEADER_LEN] = header[..].try_into().unwrap();
    header[4..8].copy_from_slice(&code.to_le_bytes());
    header[12..].copy_from_slice(&data.to_le_bytes());
    Image::parse(&header, (HEADER_LEN as i64 + code as i64 + data as i64 + more) as usize)
}

#[test]
fn every_limit_of_a_program_file_is_exact() {
    let (most, stack, end) = (MAX_CODE as u32, MIN_STACK as u32, RAM_SIZE as u32);
    let good = [
        (4, stack + 16, 0),
        (most, most + stack, 100),
        // The data may end where the memory ends.
        (8, end - 4_096, 4_096),
        (8, end - 16, 16),
    ];
    for (code, data_addr, data) in good {
        assert!(parse(code, data_addr, data, 0).is_ok(), "{code} {data_addr} {data}");
        assert_eq!(parse(code, data_addr, data, 1), Err(BadImage::Length));
        assert_eq!(parse(code, data_addr, data, -1), Err(BadImage::Length));
    }
    for code in [0, 1, 2, 3, 5, most + 1, most + 4, u32::MAX, u32::MAX - 3] {
        assert_eq!(parse(code, 0x10_0000, 0, 0), Err(BadImage::Code), "{code}");
    }
    let bad_data = [
        (4, stack, 0),
        (most, most + stack - 16, 0),
        (4, 0, 0),
        (4, 0x10_0008, 0),
        (4, 0x10_0001, 0),
        (4, end - 16, 17),
        (4, end + 16, 0),
        (4, 0xffff_fff0, 0),
        (4, 0x10_0000, u32::MAX),
    ];
    for (code, data_addr, data) in bad_data {
        assert_eq!(parse(code, data_addr, data, 0), Err(BadImage::Data), "{code} {data_addr} {data}");
    }
    let mut header: [u8; HEADER_LEN] = image_file(&[], 0x10_0000, &[])[..].try_into().unwrap();
    header[3] ^= 1;
    assert_eq!(Image::parse(&header, HEADER_LEN), Err(BadImage::Magic));
}

/// The contract never stores the pages that are blank at the start, so they must really be blank.
#[test]
fn a_page_said_to_be_blank_holds_nothing_of_the_program() {
    let mut random = Random::new(17);
    for round in 0..60 {
        // On the edge of a page, or next to it, more often than not.
        let edge = |random: &mut Random, pages: usize| {
            (random.below(pages) * PAGE_SIZE + *random.pick(&[0, 0, 4, PAGE_SIZE - 4])).max(4)
        };
        let code = edge(&mut random, 8);
        let data_addr = (code + MIN_STACK).next_multiple_of(PAGE_SIZE) + *random.pick(&[0, 16, PAGE_SIZE - 16]);
        let data = if round % 5 == 0 { 0 } else { edge(&mut random, 8) };
        let file = image_file(&vec![0xaa; code], data_addr as u32, &vec![0xaa; data]);
        let (image, body) = open_image(&file);
        let mut memory = zeroed_memory();
        memory.load(&image, body);
        for page in 0..RAM_PAGES {
            let empty = memory.page(page).iter().all(|byte| *byte == 0);
            // A program without data still has a page where they would be.
            let expected = empty && !(data == 0 && page == data_addr / PAGE_SIZE && data_addr % PAGE_SIZE != 0);
            assert_eq!(image.is_blank(page), expected, "page {page}, code {code}, data {data} at {data_addr}");
        }
    }
}
