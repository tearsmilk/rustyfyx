// Optional fixture generator. Run with Java 25 and the local 26.3 client classpath.
import net.minecraft.core.*;
import net.minecraft.world.level.*;
import net.minecraft.world.level.chunk.DataLayer;
import net.minecraft.world.phys.Vec3;
import net.minecraft.util.SimpleBitStorage;
import net.minecraft.client.DeltaTracker;
import net.minecraft.network.VarInt;
import net.minecraft.network.VarLong;
import io.netty.buffer.Unpooled;
import java.util.HexFormat;

public class Reference26 {
    static long h = 1;
    static void add(long v) { h = h * 31 + v; }
    static void result(String name) {
        System.out.printf("%s %016x%n", name, h);
        h = 1;
    }
    public static void main(String[] args) {
        for (long seed : new long[]{0, -245, 263, Long.MIN_VALUE, Long.MAX_VALUE}) {
            var rng = new net.minecraft.world.level.levelgen.LegacyRandomSource(seed);
            for (int i = 1; i <= 256; i++) {
                add(rng.nextInt(i));
                add(rng.nextInt(1073741825));
                add(rng.nextLong());
                add(Double.doubleToLongBits(rng.nextDouble()));
            }
            var noise = new net.minecraft.world.level.levelgen.synth.SimplexNoise(rng);
            for (int x = -32; x <= 32; x++) {
                for (int z = -32; z <= 32; z++) {
                    add(Float.floatToIntBits(noise.get(x / 17., z / 31.)));
                }
            }
        }
        result("noise");
        var height = LevelHeightAccessor.create(-64,384);
        for (int i = -4096; i <= 4096; i++) {
            var p = new BlockPos(i * 7919, i, 31 - i * 8191);
            var s = SectionPos.of(p);
            var c = ChunkPos.containing(p);
            add(p.asLong());
            add(BlockPos.of(p.asLong()).getY());
            add(SectionPos.sectionRelativePos(p));
            add(s.asLong());
            add(SectionPos.of(s.asLong()).y());
            add(c.pack());
            add(c.hashCode());
            add(c.getRegionX());
            add(c.getRegionLocalZ());
            add(QuartPos.fromBlock(i));
            add(QuartPos.quartLocal(i));
            add(height.getSectionIndex(i));
            SectionPos.aroundAndAtBlockPos(p, Reference26::add);
        }
        result("positions");
        var cursor = new Cursor3D(-4,-2,7,3,9,13);
        while (cursor.advance()) {
            add(cursor.nextX()); add(cursor.nextY()); add(cursor.nextZ()); add(cursor.getNextType());
        }
        result("cursor");
        for (int i = -64; i <= 64; i++) {
            var a = new Vec3(i / 4., i % 3, i / 2.);
            var b = new Vec3(-i / 4., 0, i % 7);
            BlockGetter.traverseBlocks(a,b,0,(unused,p) -> {add(p.asLong()); return null;},unused -> null);
            add(i);
        }
        result("rays");
        var light = new DataLayer(13);
        for (int i = 0; i < 4096; i += 3)
            light.set(i & 15, i >> 8, i >> 4 & 15, i * 7 & 15);
        for (byte b : light.getData()) add(b & 255);
        result("light");
        for (int bits = 1; bits <= 32; bits++) {
            var storage = new SimpleBitStorage(bits,4096);
            int mask = (int)((1L << bits) - 1);
            for (int i = 0; i < 4096; i++) storage.set(i,(i * 193939 + 17) & mask);
            for (long word : storage.getRaw()) add(word);
            for (int i = 0; i < 4096; i++) add(storage.get(i));
        }
        result("storage");
        var timer = new DeltaTracker.Timer(20,0,v -> v);
        for (long t : new long[]{9,32,55,80,113,520,573,581}) {
            timer.updatePauseState(t>=55 && t<113);
            timer.updateFrozenState(t==80 || t==573);
            timer.advanceRealTime(t);
            add(timer.advanceGameTime(t));
            add(Float.floatToIntBits(timer.getRealtimeDeltaTicks()));
            add(Float.floatToIntBits(timer.getGameTimeDeltaTicks()));
            add(Float.floatToIntBits(timer.getGameTimeDeltaPartialTick(false)));
            add(Float.floatToIntBits(timer.getGameTimeDeltaPartialTick(true)));
        }
        result("timer");
        var buf = Unpooled.buffer();
        for (long v : new long[]{0,127,128,255,16384,-1,-2147483648L,Long.MAX_VALUE,Long.MIN_VALUE}) {
            VarInt.write(buf,(int)v);
            VarLong.write(buf,v);
        }
        byte[] bytes = new byte[buf.readableBytes()];
        buf.readBytes(bytes);
        System.out.println("varints " + HexFormat.of().formatHex(bytes));
        buf.release();
    }
}
