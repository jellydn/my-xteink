//! Installing fonts, dictionaries and sleep images on the reader's SD card.
//!
//! The card is a folder on the host: the reader in **File Transfer > USB Drive** mode (X4
//! Classic and X4 Pro), or the card itself in a card reader. Folder names and file rules follow
//! CrossInk's `sd-card-fonts.md`, `dictionary.md` and the user guide's Sleep Screen section.
//!
//! Each install is first planned without touching the card, so the UI can show what it will
//! write and ask; [`apply`] then copies each file and reads it back to verify it.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::device::Model;
use crate::{Error, Result};

/// The X4, X4 Classic and X4 Pro share a 4.2" 800×480 panel (CrossInk `platformio.ini`), which
/// the reader uses in portrait. CrossInk's user guide asks for 480×800 sleep images on them.
pub const SCREEN: (u32, u32) = (480, 800);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Font,
    Dictionary,
    SleepImage,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    File(PathBuf),
    /// Made by the app, such as a converted sleep image.
    Bytes(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub kind: Kind,
    pub name: String,
    /// The folder on the card, relative to its root, such as `.fonts/Literata`.
    pub dest: PathBuf,
    pub files: Vec<(String, Source)>,
    /// What already on the card this replaces or hides, for the confirmation sheet.
    pub replaces: Option<String>,
}

impl Install {
    pub fn bytes(&self) -> u64 {
        self.files
            .iter()
            .map(|(_, src)| match src {
                Source::File(path) => std::fs::metadata(path).map_or(0, |m| m.len()),
                Source::Bytes(bytes) => bytes.len() as u64,
            })
            .sum()
    }
}

/// Refuses a folder that cannot be the reader's card, so a mis-click cannot fill the system disk.
pub fn check_card(root: &Path) -> Result<()> {
    if !root.is_dir() {
        return Err(Error::Refused(format!("{} is not a folder.", root.display())));
    }
    if root.parent().is_none() {
        return Err(Error::Refused("Choose the reader's drive, not the root of the system disk.".into()));
    }
    Ok(())
}

/// The reader reads `preferred` when it exists and `fallback` only when it does not.
fn folder_on_card(root: &Path, preferred: &'static str, fallback: &'static str) -> &'static str {
    if !root.join(preferred).is_dir() && root.join(fallback).is_dir() { fallback } else { preferred }
}

fn folder_name(path: &Path) -> Result<String> {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| Error::Refused(format!("{} has no folder name.", path.display())))
}

/// macOS tags every file and folder this app creates with `com.apple.provenance`, which cannot be
/// removed. FAT has no extended attributes, so macOS stores it in a `._<name>` AppleDouble file
/// beside the item. Delete that file so the card gets only what the user confirmed.
fn remove_apple_double(path: &Path) -> Result<()> {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else { return Ok(()) };
    let mut sidecar = std::ffi::OsString::from("._");
    sidecar.push(name);
    match std::fs::remove_file(parent.join(sidecar)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => Ok(()),
    }
}

fn files_in(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = std::fs::read_dir(dir)?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && !p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.')))
        .collect();
    files.sort();
    Ok(files)
}

/// A TrueType/OpenType file with an `fvar` table holds many weights in one file, which CrossInk
/// does not load. Google Fonts ships many families, Bitter among them, only this way.
fn is_variable_font(path: &Path) -> bool {
    let Ok(font) = std::fs::read(path) else { return false };
    let tables = font.get(4..6).map_or(0, |n| u16::from_be_bytes([n[0], n[1]]) as usize);
    (0..tables).any(|i| font.get(12 + 16 * i..16 + 16 * i) == Some(b"fvar"))
}

fn ext(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// A font family folder: `.cpfont` packs on every model, or static `.ttf`/`.otf` files on the
/// ESP32-S3 models. The reader refuses a family that mixes the two.
/// `model` is `None` until the user has read the chip and picked a model.
pub fn plan_font(root: &Path, family: &Path, model: Option<Model>) -> Result<Install> {
    let name = folder_name(family)?;
    let fonts: Vec<PathBuf> = files_in(family)?
        .into_iter()
        .filter(|p| matches!(ext(p).as_str(), "cpfont" | "ttf" | "otf"))
        .collect();
    let packs = fonts.iter().filter(|p| ext(p) == "cpfont").count();
    if fonts.is_empty() {
        return Err(Error::Refused(format!("{name} has no .cpfont, .ttf or .otf files. Choose one font family folder.")));
    }
    if packs != 0 && packs != fonts.len() {
        return Err(Error::Refused(format!("{name} mixes .cpfont with .ttf/.otf files; the reader needs one kind per family.")));
    }
    match model {
        _ if packs > 0 => {}
        Some(Model::X4Classic | Model::X4Pro) => {}
        Some(Model::X4) => {
            return Err(Error::Refused("The X4 needs .cpfont packs; convert .ttf/.otf files with CrossPoint's Font Builder.".into()));
        }
        None => {
            return Err(Error::Refused("Only the X4 Classic and X4 Pro load .ttf/.otf. Read chip info and choose your model first.".into()));
        }
    }
    if let Some(variable) = fonts.iter().find(|p| ext(p) != "cpfont" && is_variable_font(p)) {
        return Err(Error::Refused(format!(
            "{} is a variable font; the reader needs static .ttf/.otf files, one per style.",
            folder_name(variable)?
        )));
    }
    // Both folders are read and merged; `.fonts` wins on a name clash. The new family goes into
    // the folder it replaces, so `apply` removes the old files instead of leaving them behind.
    let installed = [".fonts", "fonts"]
        .into_iter()
        .map(|dir| Path::new(dir).join(&name))
        .find(|rel| root.join(rel).is_dir());
    let replaces = installed.as_ref().map(|rel| format!("the installed family {}", rel.display()));
    Ok(Install {
        kind: Kind::Font,
        dest: installed.unwrap_or_else(|| Path::new(".fonts").join(&name)),
        files: fonts.into_iter().map(|p| (folder_name(&p).unwrap(), Source::File(p))).collect(),
        name,
        replaces,
    })
}

/// A StarDict folder: one uncompressed `.idx` and a `.dict` or `.dict.dz` with the same name.
pub fn plan_dictionary(root: &Path, folder: &Path) -> Result<Install> {
    let mut folder = folder.to_path_buf();
    // A zip often extracts to Name/Name/files; the reader does not look inside nested folders.
    let subdirs: Vec<PathBuf> = std::fs::read_dir(&folder)?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    if files_in(&folder)?.is_empty() && subdirs.len() == 1 {
        folder = subdirs[0].clone();
    }
    let name = folder_name(&folder)?;
    let files = files_in(&folder)?;
    let names: Vec<String> = files.iter().map(|p| folder_name(p).unwrap()).collect();

    let Some(idx) = names.iter().find(|n| n.to_lowercase().ends_with(".idx")) else {
        let hint = if names.iter().any(|n| n.to_lowercase().ends_with(".idx.gz")) {
            " Its .idx.gz must be decompressed on a computer first."
        } else {
            ""
        };
        return Err(Error::Refused(format!("{name} has no .idx file, so it is not a StarDict dictionary.{hint}")));
    };
    let stem = &idx[..idx.len() - 4];
    let mut magic = [0u8; 2];
    std::fs::File::open(folder.join(idx))?.read_exact(&mut magic).ok();
    if magic == [0x1F, 0x8B] {
        return Err(Error::Refused(format!("{idx} is gzip-compressed; the reader needs it uncompressed.")));
    }
    if !names.iter().any(|n| *n == format!("{stem}.dict") || *n == format!("{stem}.dict.dz")) {
        return Err(Error::Refused(format!("{name} has {idx} but no {stem}.dict or {stem}.dict.dz.")));
    }

    let parent = folder_on_card(root, ".dictionaries", "dictionaries");
    let dest = Path::new(parent).join(&name);
    let replaces = root.join(&dest).is_dir().then(|| format!("the installed dictionary {}", dest.display()));
    Ok(Install {
        kind: Kind::Dictionary,
        name,
        dest,
        files: files.into_iter().filter(|p| folder_name(p).unwrap().starts_with(stem)).map(|p| (folder_name(&p).unwrap(), Source::File(p))).collect(),
        replaces,
    })
}

/// Any PNG or JPEG, converted to the 480×800 8-bit grayscale BMP the reader draws best. The
/// image fits inside white borders, like CrossInk's own Fit mode for covers, so nothing is cut.
pub fn plan_sleep_image(root: &Path, image: &Path) -> Result<Install> {
    let decoded = image::open(image)
        .map_err(|e| Error::Refused(format!("Cannot read {} as an image: {e}", image.display())))?
        .to_luma8();
    let bmp = encode_bmp(&fit(&decoded));
    let stem = image.file_stem().map_or("sleep".into(), |s| s.to_string_lossy().into_owned());
    let file = format!("{stem}.bmp");
    let dest = PathBuf::from(folder_on_card(root, ".sleep", "sleep"));
    let replaces = root.join(&dest).join(&file).is_file().then(|| format!("{}/{file}", dest.display()));
    Ok(Install { kind: Kind::SleepImage, name: file.clone(), dest, files: vec![(file, Source::Bytes(bmp))], replaces })
}

fn fit(src: &image::GrayImage) -> image::GrayImage {
    let (w, h) = SCREEN;
    let scale = (w as f64 / src.width() as f64).min(h as f64 / src.height() as f64);
    let (sw, sh) = (((src.width() as f64 * scale).round() as u32).max(1), ((src.height() as f64 * scale).round() as u32).max(1));
    let scaled = image::imageops::resize(src, sw, sh, image::imageops::FilterType::Lanczos3);
    let mut out = image::GrayImage::from_pixel(w, h, image::Luma([255]));
    image::imageops::overlay(&mut out, &scaled, (i64::from(w) - i64::from(sw)) / 2, (i64::from(h) - i64::from(sh)) / 2);
    out
}

/// An uncompressed 8-bit indexed BMP with a 256-level gray palette, rows stored bottom-up.
fn encode_bmp(img: &image::GrayImage) -> Vec<u8> {
    let (w, h) = img.dimensions();
    let row = (w as usize).div_ceil(4) * 4;
    let offset = 14 + 40 + 256 * 4;
    let size = offset + row * h as usize;
    let mut out = Vec::with_capacity(size);
    out.extend(b"BM");
    out.extend((size as u32).to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((offset as u32).to_le_bytes());
    out.extend(40u32.to_le_bytes());
    out.extend((w as i32).to_le_bytes());
    out.extend((h as i32).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(8u16.to_le_bytes());
    out.extend([0u8; 4]); // BI_RGB: no compression
    out.extend(((row * h as usize) as u32).to_le_bytes());
    out.extend(2835u32.to_le_bytes()); // 72 dpi
    out.extend(2835u32.to_le_bytes());
    out.extend(256u32.to_le_bytes());
    out.extend([0u8; 4]);
    for level in 0..=255u8 {
        out.extend([level, level, level, 0]);
    }
    for y in (0..h).rev() {
        let start = out.len();
        out.extend((0..w).map(|x| img.get_pixel(x, y).0[0]));
        out.resize(start + row, 0);
    }
    out
}

/// Copies every file into place and reads it back. Each file is written to a `.part` name
/// first, so an unplugged cable never leaves a half-written file under the real name.
///
/// A font family or dictionary owns its folder, so after every new file verifies, files left
/// from the version it replaces are removed: an old `.cpfont` beside new `.ttf` files would make
/// a mixed family the reader refuses. The shared sleep folder is never cleaned.
pub fn apply(root: &Path, install: &Install) -> Result<()> {
    check_card(root)?;
    let dir = root.join(&install.dest);
    let created: Vec<PathBuf> = dir.ancestors().take_while(|d| *d != root && !d.exists()).map(Path::to_path_buf).collect();
    std::fs::create_dir_all(&dir)?;
    for folder in &created {
        remove_apple_double(folder)?;
    }
    for (name, source) in &install.files {
        let data = match source {
            Source::File(path) => std::fs::read(path)?,
            Source::Bytes(bytes) => bytes.clone(),
        };
        let part = dir.join(format!("{name}.part"));
        std::fs::write(&part, &data)?;
        std::fs::rename(&part, dir.join(name))?;
        if Sha256::digest(std::fs::read(dir.join(name))?) != Sha256::digest(&data) {
            return Err(Error::Refused(format!("{name} did not read back the same from the card.")));
        }
        remove_apple_double(&dir.join(name))?;
    }
    if install.kind != Kind::SleepImage {
        for old in files_in(&dir)? {
            if !install.files.iter().any(|(name, _)| old.file_name().is_some_and(|n| n == name.as_str())) {
                std::fs::remove_file(old)?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An sfnt header with these table tags and no table data, enough for the `fvar` check.
    fn sfnt(tags: &[&[u8; 4]]) -> Vec<u8> {
        let mut font = vec![0, 1, 0, 0];
        font.extend((tags.len() as u16).to_be_bytes());
        font.extend([0u8; 6]);
        for tag in tags {
            font.extend(*tag);
            font.extend([0u8; 12]);
        }
        font
    }

    fn touch(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn font_family_rules() {
        let src = tempfile::tempdir().unwrap();
        let card = tempfile::tempdir().unwrap();
        let ttf = src.path().join("Bitter");
        touch(&ttf.join("Bitter-Regular.ttf"), b"ttf");
        touch(&ttf.join("OFL.txt"), b"license");

        let plan = plan_font(card.path(), &ttf, Some(Model::X4Classic)).unwrap();
        assert_eq!(plan.dest, Path::new(".fonts/Bitter"));
        assert_eq!(plan.files.len(), 1, "only font files are copied");
        assert!(plan_font(card.path(), &ttf, Some(Model::X4)).is_err(), "the X4 cannot load .ttf");
        assert!(plan_font(card.path(), &ttf, None).is_err(), "an unknown model never gets .ttf");

        // Google Fonts' Bitter[wght].ttf: an sfnt whose second table is `fvar`.
        let variable = src.path().join("BitterVF");
        touch(&variable.join("Bitter[wght].ttf"), &sfnt(&[b"cmap", b"fvar", b"glyf"]));
        assert!(matches!(plan_font(card.path(), &variable, Some(Model::X4Classic)), Err(Error::Refused(why)) if why.contains("variable")));

        touch(&ttf.join("Bitter_12.cpfont"), b"pack");
        assert!(plan_font(card.path(), &ttf, Some(Model::X4Classic)).is_err(), "mixed kinds are refused");

        let packs = src.path().join("Literata");
        touch(&packs.join("Literata_12.cpfont"), b"pack");
        touch(&card.path().join("fonts/Literata/old.cpfont"), b"old");
        let plan = plan_font(card.path(), &packs, None).unwrap();
        assert_eq!(plan.replaces.as_deref(), Some("the installed family fonts/Literata"));
        apply(card.path(), &plan).unwrap();
        let left: Vec<_> = std::fs::read_dir(card.path().join("fonts/Literata")).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["Literata_12.cpfont"], "the old family is replaced in place, not left beside a new copy");
        assert!(!card.path().join(".fonts").exists());
    }

    #[test]
    fn dictionary_goes_where_the_reader_looks() {
        let src = tempfile::tempdir().unwrap();
        let dict = src.path().join("Webster");
        touch(&dict.join("Webster/web.idx"), b"\0index");
        touch(&dict.join("Webster/web.dict.dz"), b"data");
        touch(&dict.join("Webster/web.ifo"), b"info");

        let card = tempfile::tempdir().unwrap();
        let plan = plan_dictionary(card.path(), &dict).unwrap();
        assert_eq!(plan.dest, Path::new(".dictionaries/Webster"), "the nested folder is flattened");
        assert_eq!(plan.files.len(), 3);

        // With only /dictionaries/ on the card, a new /.dictionaries/ would hide the old ones.
        std::fs::create_dir(card.path().join("dictionaries")).unwrap();
        assert_eq!(plan_dictionary(card.path(), &dict).unwrap().dest, Path::new("dictionaries/Webster"));
        std::fs::create_dir(card.path().join(".dictionaries")).unwrap();
        assert_eq!(plan_dictionary(card.path(), &dict).unwrap().dest, Path::new(".dictionaries/Webster"));
    }

    #[test]
    fn dictionary_without_usable_index_is_refused() {
        let card = tempfile::tempdir().unwrap();
        let src = tempfile::tempdir().unwrap();
        let gz = src.path().join("Gz");
        touch(&gz.join("a.idx.gz"), b"x");
        touch(&gz.join("a.dict"), b"x");
        assert!(matches!(plan_dictionary(card.path(), &gz), Err(Error::Refused(why)) if why.contains("decompressed")));

        let disguised = src.path().join("Disguised");
        touch(&disguised.join("a.idx"), &[0x1F, 0x8B, 8, 0]);
        touch(&disguised.join("a.dict"), b"x");
        assert!(plan_dictionary(card.path(), &disguised).is_err());

        let unmatched = src.path().join("Unmatched");
        touch(&unmatched.join("a.idx"), b"\0");
        touch(&unmatched.join("b.dict"), b"x");
        assert!(plan_dictionary(card.path(), &unmatched).is_err());
    }

    #[test]
    fn sleep_image_is_a_bottom_up_480x800_gray_bmp() {
        let src = tempfile::tempdir().unwrap();
        // 200×100 landscape, white except a black top-left quadrant, so a flip in either axis shows.
        let img = image::GrayImage::from_fn(200, 100, |x, y| image::Luma([if x < 100 && y < 50 { 0 } else { 255 }]));
        let path = src.path().join("cat.png");
        img.save(&path).unwrap();
        let card = tempfile::tempdir().unwrap();

        let plan = plan_sleep_image(card.path(), &path).unwrap();
        assert_eq!((plan.dest.as_path(), plan.name.as_str()), (Path::new(".sleep"), "cat.bmp"));
        let Source::Bytes(bmp) = &plan.files[0].1 else { panic!() };
        let u32_at = |i: usize| u32::from_le_bytes(bmp[i..i + 4].try_into().unwrap());
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!((u32_at(18), u32_at(22)), (480, 800));
        assert_eq!(bmp[28], 8, "8 bits per pixel");
        assert_eq!(bmp.len(), 1078 + 480 * 800);
        // Fit: the picture becomes 480×240 at rows 280..520 from the top; its black quadrant
        // lands at x 0..240, rows 280..400.
        let pixel = |x: usize, y_from_top: usize| bmp[1078 + (799 - y_from_top) * 480 + x];
        assert_eq!(pixel(10, 10), 255, "top border is white");
        assert_eq!(pixel(10, 300), 0, "the black quadrant is at the top left");
        assert_eq!(pixel(10, 500), 255, "rows are not flipped");
        assert_eq!(pixel(470, 300), 255, "columns are not flipped");
        assert_eq!(pixel(10, 790), 255, "bottom border is white");

        // With only /sleep/ on the card, the reader would ignore a new /.sleep/.
        std::fs::create_dir(card.path().join("sleep")).unwrap();
        assert_eq!(plan_sleep_image(card.path(), &path).unwrap().dest, Path::new("sleep"));
    }

    #[test]
    fn apply_writes_and_verifies_without_leftovers() {
        let src = tempfile::tempdir().unwrap();
        let card = tempfile::tempdir().unwrap();
        let fam = src.path().join("Lexend");
        touch(&fam.join("Lexend_12.cpfont"), b"twelve");
        let plan = plan_font(card.path(), &fam, None).unwrap();
        apply(card.path(), &plan).unwrap();
        let dir = card.path().join(".fonts/Lexend");
        assert_eq!(std::fs::read(dir.join("Lexend_12.cpfont")).unwrap(), b"twelve");
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no .part file is left");
        assert!(check_card(Path::new("/")).is_err());

        // Replacing the .cpfont family with static .ttf files must not leave a mixed family.
        let ttf = src.path().join("ttf/Lexend");
        touch(&ttf.join("Lexend-Regular.ttf"), &sfnt(&[b"cmap", b"glyf"]));
        let plan = plan_font(card.path(), &ttf, Some(Model::X4Classic)).unwrap();
        assert!(plan.replaces.is_some());
        apply(card.path(), &plan).unwrap();
        let left: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left, ["Lexend-Regular.ttf"]);

        // The shared sleep folder keeps the other images.
        touch(&card.path().join(".sleep/other.bmp"), b"bmp");
        let png = src.path().join("new.png");
        image::GrayImage::new(4, 4).save(&png).unwrap();
        apply(card.path(), &plan_sleep_image(card.path(), &png).unwrap()).unwrap();
        assert!(card.path().join(".sleep/other.bmp").is_file());
    }
}
