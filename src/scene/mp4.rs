//! Wadah MP4 (video H.264, audio MP3 disalin apa adanya) dan pembaca frame MP3.

/// Lagu MP3 yang sudah dipecah per frame.
pub struct Mp3 {
    pub rate: u32,
    pub channels: u16,
    /// Jumlah sampel per frame (1152, atau 576 untuk MPEG-2).
    pub samples: u32,
    pub frames: Vec<Vec<u8>>,
}

/// (panjang frame, sample rate, kanal, sampel per frame) dari 4 byte header Layer III.
fn header(h: &[u8]) -> Option<(usize, u32, u16, u32)> {
    if h.len() < 4 || h[0] != 0xFF || h[1] & 0xE0 != 0xE0 || (h[1] >> 1) & 3 != 1 {
        return None;
    }
    let version = (h[1] >> 3) & 3; // 3 = MPEG1, 2 = MPEG2, 0 = MPEG2.5
    let (bitrate, rate) = ((h[2] >> 4) as usize, ((h[2] >> 2) & 3) as usize);
    if version == 1 || bitrate == 0 || bitrate == 15 || rate == 3 {
        return None;
    }
    let kbps = if version == 3 { [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320][bitrate] } else { [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160][bitrate] };
    let rate = [44100, 48000, 32000][rate] >> [2, 0, 1, 0][version as usize];
    let samples = if version == 3 { 1152 } else { 576 };
    let length = (samples / 8 * kbps * 1000 / rate) as usize + ((h[2] >> 1) & 1) as usize;
    Some((length, rate, if h[3] >> 6 == 3 { 1 } else { 2 }, samples))
}

impl Mp3 {
    pub fn parse(data: &[u8]) -> Option<Mp3> {
        let mut at = 0;
        // Tag ID3v2 di awal berkas.
        if data.len() > 10 && &data[..3] == b"ID3" {
            at = 10 + data[6..10].iter().fold(0usize, |a, &b| (a << 7) | (b & 0x7F) as usize);
        }
        let mut out: Option<Mp3> = None;
        while at + 4 <= data.len() {
            let found = header(&data[at..]).filter(|&(len, ..)| at + len <= data.len());
            // Frame pertama harus diikuti frame lain agar tidak salah kenal.
            let trusted = found.filter(|&(len, ..)| out.is_some() || at + len + 4 > data.len() || header(&data[at + len..]).is_some());
            let Some((len, rate, channels, samples)) = trusted else {
                at += 1;
                continue;
            };
            let song = out.get_or_insert(Mp3 { rate, channels, samples, frames: Vec::new() });
            let frame = &data[at..at + len];
            // Frame info (Xing/Info) tidak berisi suara.
            let info = song.frames.is_empty() && frame.windows(4).take(40).any(|w| w == b"Xing" || w == b"Info");
            if song.rate == rate && !info {
                song.frames.push(frame.to_vec());
            }
            at += len;
        }
        out.filter(|s| !s.frames.is_empty())
    }

    pub fn seconds(&self) -> f32 {
        self.frames.len() as f32 * self.samples as f32 / self.rate as f32
    }

    /// Frame untuk `length` detik mulai detik ke-`start`.
    pub fn cut(&self, start: f32, length: f32) -> &[Vec<u8>] {
        let per = self.samples as f32 / self.rate as f32;
        let from = ((start / per) as usize).min(self.frames.len());
        let to = (from + (length / per).ceil() as usize).min(self.frames.len());
        &self.frames[from..to]
    }
}

fn atom(name: &[u8; 4], parts: &[&[u8]]) -> Vec<u8> {
    let size = 8 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut out = (size as u32).to_be_bytes().to_vec();
    out.extend_from_slice(name);
    parts.iter().for_each(|p| out.extend_from_slice(p));
    out
}

/// Deretan angka 32-bit big-endian.
fn words(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

const MATRIX: [u32; 9] = [0x10000, 0, 0, 0, 0x10000, 0, 0, 0, 0x40000000];

struct Track<'a> {
    id: u32,
    audio: bool,
    timescale: u32,
    /// Lama tiap sampel dalam timescale.
    delta: u32,
    samples: &'a [Vec<u8>],
    offset: u32,
    size: (u32, u32),
    entry: Vec<u8>,
    keys: Vec<u32>,
}

impl Track<'_> {
    fn atom(&self) -> Vec<u8> {
        let count = self.samples.len() as u32;
        let duration = count * self.delta;
        let millis = (duration as u64 * 1000 / self.timescale as u64) as u32;
        let mut tkhd = words(&[3, 0, 0, self.id, 0, millis, 0, 0, 0]);
        tkhd.extend_from_slice(&[0, 0, 0, 0]);
        tkhd[32..36].copy_from_slice(&if self.audio { [1, 0, 0, 0] } else { [0; 4] });
        tkhd.extend(words(&MATRIX));
        tkhd.extend(words(&[self.size.0 << 16, self.size.1 << 16]));
        let mdhd = words(&[0, 0, 0, self.timescale, duration, 0x55C40000]);
        let mut hdlr = words(&[0, 0]);
        hdlr.extend_from_slice(if self.audio { b"soun" } else { b"vide" });
        hdlr.extend(words(&[0, 0, 0]));
        hdlr.push(0);
        let media = if self.audio { atom(b"smhd", &[&words(&[0, 0])]) } else { atom(b"vmhd", &[&words(&[1, 0, 0])]) };
        let dinf = atom(b"dinf", &[&atom(b"dref", &[&words(&[0, 1]), &atom(b"url ", &[&words(&[1])])])]);

        let mut stsz = words(&[0, 0, count]);
        stsz.extend(self.samples.iter().flat_map(|s| (s.len() as u32).to_be_bytes()));
        let mut tables = vec![
            atom(b"stsd", &[&words(&[0, 1]), &self.entry]),
            atom(b"stts", &[&words(&[0, 1, count, self.delta])]),
            atom(b"stsc", &[&words(&[0, 1, 1, count, 1])]),
            atom(b"stsz", &[&stsz]),
            atom(b"stco", &[&words(&[0, 1, self.offset])]),
        ];
        if !self.keys.is_empty() {
            tables.push(atom(b"stss", &[&words(&[0, self.keys.len() as u32]), &words(&self.keys)]));
        }
        let stbl = atom(b"stbl", &tables.iter().map(|t| t.as_slice()).collect::<Vec<_>>());
        let minf = atom(b"minf", &[&media, &dinf, &stbl]);
        let mdia = atom(b"mdia", &[&atom(b"mdhd", &[&mdhd]), &atom(b"hdlr", &[&hdlr]), &minf]);
        atom(b"trak", &[&atom(b"tkhd", &[&tkhd]), &mdia])
    }
}

/// Video H.264. `frames` berisi NAL tanpa start code beserta penanda frame utuh.
pub struct Movie<'a> {
    pub width: usize,
    pub height: usize,
    pub fps: u32,
    pub sps: &'a [u8],
    pub pps: &'a [u8],
    pub frames: &'a [(Vec<u8>, bool)],
}

fn video_entry(m: &Movie) -> Vec<u8> {
    let mut avcc = vec![1, m.sps[1], m.sps[2], m.sps[3], 0xFF, 0xE1];
    avcc.extend((m.sps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(m.sps);
    avcc.push(1);
    avcc.extend((m.pps.len() as u16).to_be_bytes());
    avcc.extend_from_slice(m.pps);
    let mut body = words(&[0, 1, 0, 0, 0, 0]);
    body.extend((m.width as u16).to_be_bytes());
    body.extend((m.height as u16).to_be_bytes());
    body.extend(words(&[0x480000, 0x480000, 0]));
    body.extend([0, 1]);
    body.extend([0; 32]);
    body.extend([0, 24, 0xFF, 0xFF]);
    atom(b"avc1", &[&body, &atom(b"avcC", &[&avcc])])
}

/// Panjang descriptor ESDS dalam satu byte (semua isinya pendek).
fn descriptor(tag: u8, data: &[u8]) -> Vec<u8> {
    let mut out = vec![tag, data.len() as u8];
    out.extend_from_slice(data);
    out
}

fn audio_entry(song: &Mp3) -> Vec<u8> {
    // 0x6B = MPEG-1 audio, 0x69 = MPEG-2 audio.
    let kind = if song.samples == 1152 { 0x6B } else { 0x69 };
    let mut config = vec![kind, 0x15, 0, 0, 0];
    config.extend(words(&[0, 0]));
    let mut es = vec![0, 2, 0];
    es.extend(descriptor(4, &config));
    es.extend(descriptor(6, &[2]));
    let mut body = words(&[0, 1, 0, 0]);
    body.extend(song.channels.to_be_bytes());
    body.extend([0, 16, 0, 0, 0, 0]);
    body.extend((song.rate << 16).to_be_bytes());
    atom(b"mp4a", &[&body, &atom(b"esds", &[&words(&[0]), &descriptor(3, &es)])])
}

/// Menyatukan video dan (bila ada) audio menjadi satu berkas MP4.
pub fn mp4(movie: &Movie, audio: Option<(&Mp3, &[Vec<u8>])>) -> Vec<u8> {
    // Sampel video diawali panjang NAL 4 byte.
    let video: Vec<Vec<u8>> = movie.frames.iter().map(|(nal, _)| [(nal.len() as u32).to_be_bytes().as_slice(), nal].concat()).collect();
    let ftyp = atom(b"ftyp", &[b"isom", &words(&[0x200]), b"isomiso2avc1mp41"]);
    let mut data: Vec<u8> = video.concat();
    let start = ftyp.len() as u32 + 8;
    let sound_at = start + data.len() as u32;
    if let Some((_, frames)) = audio {
        frames.iter().for_each(|f| data.extend_from_slice(f));
    }
    let mut tracks = vec![Track {
        id: 1,
        audio: false,
        timescale: movie.fps * 1000,
        delta: 1000,
        samples: &video,
        offset: start,
        size: (movie.width as u32, movie.height as u32),
        entry: video_entry(movie),
        keys: movie.frames.iter().enumerate().filter(|f| f.1 .1).map(|f| f.0 as u32 + 1).collect(),
    }];
    let mut millis = movie.frames.len() as u64 * 1000 / movie.fps as u64;
    if let Some((song, frames)) = audio.filter(|a| !a.1.is_empty()) {
        millis = millis.max(frames.len() as u64 * song.samples as u64 * 1000 / song.rate as u64);
        tracks.push(Track { id: 2, audio: true, timescale: song.rate, delta: song.samples, samples: frames, offset: sound_at, size: (0, 0), entry: audio_entry(song), keys: Vec::new() });
    }
    let mut mvhd = words(&[0, 0, 0, 1000, millis as u32, 0x10000, 0x01000000, 0, 0]);
    mvhd.extend(words(&MATRIX));
    mvhd.extend(words(&[0, 0, 0, 0, 0, 0, tracks.len() as u32 + 1]));
    let mut parts = vec![atom(b"mvhd", &[&mvhd])];
    parts.extend(tracks.iter().map(|t| t.atom()));
    let moov = atom(b"moov", &parts.iter().map(|p| p.as_slice()).collect::<Vec<_>>());
    [ftyp, atom(b"mdat", &[&data]), moov].concat()
}
