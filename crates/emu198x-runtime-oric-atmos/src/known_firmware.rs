//! The published dumps of the Oric firmware, by chip, size and SHA-1.
//!
//! The names and checksums are those of MAME's ROM sets `oric1` and `orica`.
//! `emu198x-shell` finds a chip by them whatever its file is called, on its own
//! or in a set's zip.

use emu198x_shell::{DumpPart, KnownFirmware};

use crate::profiles::{BIOS_FIRMWARE_ID, Model, ORIC1_FIRMWARE_ID};

/// Tangerine's own ROMs. Later BASICs by other authors load as unknown.
const ORIC_1: &[KnownFirmware] = &[
    KnownFirmware::new(
        ORIC1_FIRMWARE_ID,
        &[DumpPart::whole(
            "basic10.rom",
            0x4000,
            "333116e6884d85aaa4dfc7578a91cceeea66d016",
        )],
    ),
    KnownFirmware::new(
        ORIC1_FIRMWARE_ID,
        &[DumpPart::whole(
            "basic10uk.rom",
            0x4000,
            "84759cc8faae53070f1c8ce8408982a0edcb0796",
        )],
    ),
];
const ATMOS: &[KnownFirmware] = &[
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "basic11b.rom",
            0x4000,
            "9451a1a09d8f75944dbd6f91193fc360f1de80ac",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "bas11_uk.rom",
            0x4000,
            "589ff66fac8e06d65af3369491faa67a71f1322a",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "bas11_fr.rom",
            0x4000,
            "2a4583df3b59ca454d67d5631f242c96ec4cf99a",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "bas11_de.rom",
            0x4000,
            "b01cabb1a21980a6785a2fe37a8f8572c892123f",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "bas11_es.rom",
            0x4000,
            "4fdbadd68db9ab8ad1cd56b4e5cbe51a9c3f11ae",
        )],
    ),
    KnownFirmware::new(
        BIOS_FIRMWARE_ID,
        &[DumpPart::whole(
            "bas11_se.rom",
            0x4000,
            "ce53acf84baec6ab5cbac9f9cefa71b3efeb2ead",
        )],
    ),
];

pub(crate) const fn known_firmware(model: Model) -> &'static [KnownFirmware] {
    match model {
        Model::Oric1 | Model::Oric1Ram16K => ORIC_1,
        Model::Atmos => ATMOS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_dump_is_for_an_image_its_model_takes() {
        for model in Model::ALL {
            let sources = model.firmware_sources();
            for entry in known_firmware(model) {
                assert!(
                    sources.iter().any(|source| source.id == entry.id),
                    "{model:?}: {}",
                    entry.id
                );
                assert_eq!(entry.image_size(), 0x4000, "{model:?}: {}", entry.id);
                for part in entry.parts {
                    assert!(part.offset + part.length <= part.size, "{}", part.chip);
                    assert_eq!(part.sha1.len(), 40, "{}", part.chip);
                }
            }
        }
    }
}
