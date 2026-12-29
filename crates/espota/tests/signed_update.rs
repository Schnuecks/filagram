//! The file `install/sign.sh` makes for the online update passes the checks of the station,
//! and nothing else does. Needs `openssl`, like the release build.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use espota::{ImageHash, SIGNATURE_LEN, is_signed};
use sha2::{Digest, Sha256};

/// How `openssl` begins an Ed25519 public key in DER form.
const DER_PREFIX: [u8; 12] = [0x30, 0x2a, 0x30, 0x05, 0x06, 0x03, 0x2b, 0x65, 0x70, 0x03, 0x21, 0x00];

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("espota-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    /// Makes a key pair; returns the public key.
    fn key(&self, name: &str) -> [u8; 32] {
        let private = self.0.join(format!("{name}.pem"));
        let public = self.0.join(format!("{name}.der"));
        let openssl = |args: &[&str]| assert!(Command::new("openssl").args(args).status().unwrap().success());
        openssl(&["genpkey", "-algorithm", "ed25519", "-out", private.to_str().unwrap()]);
        let (private, public) = (private.to_str().unwrap(), public.to_str().unwrap());
        openssl(&["pkey", "-in", private, "-pubout", "-outform", "DER", "-out", public]);
        std::fs::read(public).unwrap()[12..].try_into().unwrap()
    }

    fn sign(&self, private: &str, image: &[u8], public: &str) -> Output {
        std::fs::write(self.0.join("app.bin"), image).unwrap();
        Command::new("sh")
            .arg(root().join("install/sign.sh"))
            .args([private, "app.bin", "update.bin", public])
            .current_dir(&self.0)
            .output()
            .unwrap()
    }

    fn update(&self) -> Vec<u8> {
        std::fs::read(self.0.join("update.bin")).unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn image() -> Vec<u8> {
    let mut image: Vec<u8> = (0..10_000u32).map(|i| (i * 7) as u8).collect();
    let hash = Sha256::digest(&image);
    image.extend_from_slice(&hash);
    image
}

/// What the station does with a downloaded update.
fn accepts(key: &[u8; 32], update: &[u8]) -> bool {
    let (signature, image) = update.split_first_chunk::<SIGNATURE_LEN>().unwrap();
    let mut hash = ImageHash::new();
    image.chunks(4096).for_each(|sector| hash.update(sector));
    hash.finish().is_some_and(|hash| is_signed(key, &hash, signature))
}

#[test]
fn only_the_signed_image_passes() {
    let dir = Dir::new("signed");
    let key = dir.key("release");
    let other = dir.key("other");
    let image = image();
    let output = dir.sign("release.pem", &image, "release.der");
    assert!(output.status.success(), "{output:?}");
    let update = dir.update();
    assert_eq!(update[SIGNATURE_LEN..], image);
    assert!(accepts(&key, &update));
    assert!(!accepts(&other, &update));

    // A changed signature, and another image with a correct hash of its own
    let mut changed = update.clone();
    changed[10] ^= 1;
    assert!(!accepts(&key, &changed));
    let mut changed = update.clone();
    changed[SIGNATURE_LEN + 100] ^= 1;
    assert!(!accepts(&key, &changed));
    let end = changed.len() - 32;
    let hash = Sha256::digest(&changed[SIGNATURE_LEN..end]);
    changed[end..].copy_from_slice(&hash);
    assert!(!accepts(&key, &changed));

    // Without a signature, as the plain image is
    assert!(!accepts(&key, &[&[0u8; SIGNATURE_LEN][..], &image].concat()));
}

#[test]
fn the_script_refuses_what_the_station_would() {
    let dir = Dir::new("refused");
    dir.key("release");
    dir.key("other");
    // Signed with a key the firmware does not know
    assert!(!dir.sign("other.pem", &image(), "release.der").status.success());
    // An image without its hash at the end
    assert!(!dir.sign("release.pem", &image()[..5000], "release.der").status.success());
    assert!(!dir.0.join("update.bin").exists());
}

#[test]
fn the_built_in_key_is_an_ed25519_key() {
    let der = std::fs::read(root().join("firmware/update-key.der")).unwrap();
    assert_eq!(der.len(), 44);
    assert_eq!(der[..12], DER_PREFIX);
}
