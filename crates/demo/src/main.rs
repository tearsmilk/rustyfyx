use rustyfyx_world::World;
use std::fs::File;
use std::io::{self, BufWriter, Write};

fn arch() -> World {
    let mut world = World::default();
    for x in -12_i64..=12 {
        for y in 0_i64..=17 {
            let r2 = x * x + (y - 7).max(0).pow(2);
            let foot = y < 2 && (6..=12).contains(&x.abs());
            let cap = y >= 13 && x.abs() <= 1;
            if (49..=100).contains(&r2) || foot || cap {
                let depth = if foot || cap { 3 } else { 2 };
                for z in -depth..depth {
                    world.set([x, y, z], true);
                }
            }
        }
    }
    world
}

fn write_obj(world: &World, mut out: impl Write) -> io::Result<usize> {
    writeln!(out, "o Arch")?;
    let mut count = 0;
    for quad in world.surface() {
        for [x, y, z] in quad {
            writeln!(out, "v {x} {y} {z}")?;
        }
        let i = count * 4 + 1;
        writeln!(out, "f {i} {} {} {}", i + 1, i + 2, i + 3)?;
        count += 1;
    }
    out.flush()?;
    Ok(count)
}

fn main() -> io::Result<()> {
    let world = arch();
    let out = BufWriter::new(File::create_new("arch.obj")?);
    let faces = write_obj(&world, out)?;
    println!(
        "arch.obj | {} chunks | {} voxels | {faces} faces",
        world.chunk_count(),
        world.voxels().count()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obj_uses_one_based_indices() {
        let mut world = World::default();
        world.set([0; 3], true);
        let mut bytes = Vec::new();
        assert_eq!(write_obj(&world, &mut bytes).unwrap(), 6);
        let obj = String::from_utf8(bytes).unwrap();
        assert_eq!(obj.lines().filter(|l| l.starts_with("v ")).count(), 24);
        assert!(obj.contains("f 1 2 3 4\n"));
        assert!(obj.ends_with("f 21 22 23 24\n"));
    }
}
