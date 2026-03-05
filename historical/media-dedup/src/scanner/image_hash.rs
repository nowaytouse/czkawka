use image::DynamicImage;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HashType {
    Mean,
    Gradient,
    Blockhash,
    VertGradient,
    DoubleGradient,
}

pub fn compute_hash(img: &DynamicImage, hash_type: HashType, hash_size: u32) -> Vec<u8> {
    match hash_type {
        HashType::Mean => mean_hash(img, hash_size),
        HashType::Gradient => gradient_hash(img, hash_size),
        HashType::Blockhash => blockhash(img, hash_size),
        HashType::VertGradient => vert_gradient_hash(img, hash_size),
        HashType::DoubleGradient => double_gradient_hash(img, hash_size),
    }
}

fn mean_hash(img: &DynamicImage, size: u32) -> Vec<u8> {
    let img = img.resize_exact(size, size, image::imageops::FilterType::Lanczos3).to_luma8();
    let avg: u32 = img.pixels().map(|p| p[0] as u32).sum::<u32>() / (size * size);
    
    let mut hash = vec![0u8; ((size * size + 7) / 8) as usize];
    for (i, pixel) in img.pixels().enumerate() {
        if pixel[0] as u32 > avg {
            hash[i / 8] |= 1 << (i % 8);
        }
    }
    hash
}

fn gradient_hash(img: &DynamicImage, size: u32) -> Vec<u8> {
    let img = img.resize_exact(size + 1, size, image::imageops::FilterType::Lanczos3).to_luma8();
    let mut hash = vec![0u8; ((size * size + 7) / 8) as usize];
    
    let mut idx = 0;
    for y in 0..size {
        for x in 0..size {
            let left = img.get_pixel(x, y)[0];
            let right = img.get_pixel(x + 1, y)[0];
            if left < right {
                hash[idx / 8] |= 1 << (idx % 8);
            }
            idx += 1;
        }
    }
    hash
}

fn vert_gradient_hash(img: &DynamicImage, size: u32) -> Vec<u8> {
    let img = img.resize_exact(size, size + 1, image::imageops::FilterType::Lanczos3).to_luma8();
    let mut hash = vec![0u8; ((size * size + 7) / 8) as usize];
    
    let mut idx = 0;
    for y in 0..size {
        for x in 0..size {
            let top = img.get_pixel(x, y)[0];
            let bottom = img.get_pixel(x, y + 1)[0];
            if top < bottom {
                hash[idx / 8] |= 1 << (idx % 8);
            }
            idx += 1;
        }
    }
    hash
}

fn double_gradient_hash(img: &DynamicImage, size: u32) -> Vec<u8> {
    let h1 = gradient_hash(img, size);
    let h2 = vert_gradient_hash(img, size);
    h1.into_iter().chain(h2).collect()
}

fn blockhash(img: &DynamicImage, size: u32) -> Vec<u8> {
    let img = img.resize_exact(size, size, image::imageops::FilterType::Lanczos3).to_luma8();
    let block_size = 4;
    let blocks = size / block_size;
    
    let mut hash = vec![0u8; ((blocks * blocks + 7) / 8) as usize];
    let mut idx = 0;
    
    for by in 0..blocks {
        for bx in 0..blocks {
            let mut sum = 0u32;
            for y in 0..block_size {
                for x in 0..block_size {
                    sum += img.get_pixel(bx * block_size + x, by * block_size + y)[0] as u32;
                }
            }
            let avg = sum / (block_size * block_size);
            if avg > 128 {
                hash[idx / 8] |= 1 << (idx % 8);
            }
            idx += 1;
        }
    }
    hash
}

pub fn hamming_distance(a: &[u8], b: &[u8]) -> u32 {
    a.iter().zip(b.iter()).map(|(x, y)| (x ^ y).count_ones()).sum()
}
