"""Aiuto di clone.sh: controlla i registri delle transazioni corretti dal programma, con un'implementazione indipendente."""
import struct, sys, uuid

M = 0xFFFFFFFF


def rol(x, n):
    return ((x << n) | (x >> (32 - n))) & M


def marvin(d):
    lo, hi = 0x7A4E55C5, 0x82EF4D88
    d = d + b"\x80" + bytes(3 - len(d) % 4) + bytes(4)
    for (x,) in struct.iter_unpack("<I", d):
        lo = (lo + x) & M
        hi ^= lo
        lo = (rol(lo, 20) + hi) & M
        hi = rol(hi, 9) ^ lo
        lo = (rol(lo, 27) + hi) & M
        hi = rol(hi, 19)
    return lo | hi << 32


def voci(b):
    o = 512
    while b[o : o + 4] == b"HvLE":
        n = struct.unpack_from("<I", b, o + 4)[0]
        e = b[o : o + n]
        h1, h2 = struct.unpack_from("<QQ", e, 24)
        if marvin(e[40:]) != h1 or marvin(e[:32]) != h2:
            break
        yield e
        o += n


if sys.argv[1] == "mbr":  # Trasforma una configurazione GPT in una per dischi MBR.
    b = open(sys.argv[2], "rb").read()
    d = uuid.UUID("376e5397-7d1f-4e4f-a668-5a62c1269e60").bytes_le
    b = b.replace(bytes(4) + d, struct.pack("<II", 1, 0x273E4CFE) + bytes(12))
    open(sys.argv[3], "wb").write(b)
else:
    prima, dopo = (open(p, "rb").read() for p in sys.argv[1:3])
    a, z = (uuid.UUID(x).bytes_le for x in sys.argv[3:5])
    va, vz = list(voci(prima)), list(voci(dopo))
    assert len(va) == len(vz) > 0, "numero di voci valide diverso"
    diverse = sum(x != y for x, y in zip(va, vz))
    assert a not in b"".join(vz), "resta un identificativo vecchio"
    assert len(prima) == len(dopo)
    print(f"OK   transazioni: {len(vz)} voci valide, {diverse} corrette")
