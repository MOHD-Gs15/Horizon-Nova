#!/usr/bin/env python3
"""Horizon Nova - libkernel symbol tooling for PS4 firmware 12.52 bring-up.

Parses PS4 module dumps (decrypted libkernel dumps, eboot.bin, .sprx/.prx ELF)
and answers the three questions the 12.52 port depends on:

  1. exports   - map every exported symbol of a libkernel dump to its address
  2. imports   - list every dynamic symbol a built binary needs (undefined syms)
  3. diff      - two export maps -> added / removed / moved symbols
  4. check     - does a console's libkernel satisfy the app's required symbols?

Accepts raw ELF64 files and SELF files with an embedded ELF (scans for the ELF
magic in the first megabyte). Exports are read from .dynsym/.dynstr (or the
dynamic segment when sections are stripped). Zero external dependencies.

Examples:
  python3 libkernel_diff.py exports libkernel_12.52.dump -o lk_1252.json
  python3 libkernel_diff.py exports libkernel_13.52.dump -o lk_1352.json
  python3 libkernel_diff.py diff lk_1252.json lk_1352.json
  python3 libkernel_diff.py imports eboot.bin -o required.txt
  python3 libkernel_diff.py check required.txt lk_1252.json
"""
import argparse
import json
import struct
import sys
from pathlib import Path

ELF_MAGIC = b"\x7fELF"
SELF_MAGIC = b"\x00SCE"
SHT_DYNSYM = 11
SHT_DYNAMIC = 6
SHN_UNDEF = 0


def find_elf(data: bytes) -> int:
    """Offset of the ELF header (0 for a plain ELF, otherwise inside a SELF)."""
    if data[:4] == ELF_MAGIC:
        return 0
    off = data.find(ELF_MAGIC, 0, 1024 * 1024)
    if off < 0:
        raise ValueError(
            "no ELF header found (is this a dump at all? SELF dumps must be decrypted first)"
        )
    return off


def parse_elf(data: bytes):
    """Return (sections, dynsym_entries) of an ELF64."""
    off = find_elf(data)
    hdr = data[off : off + 64]
    if len(hdr) < 64 or hdr[4] != 2:  # EI_CLASS == ELFCLASS64
        raise ValueError("not a 64-bit ELF (PS4 modules are always ELF64)")
    e_shoff, = struct.unpack_from("<Q", hdr, 0x28)
    e_shentsize, e_shnum, _e_shstrndx = struct.unpack_from("<HHH", hdr, 0x3A)

    sections = []
    if e_shoff and e_shnum:
        for i in range(e_shnum):
            sh = data[off + e_shoff + i * e_shentsize : off + e_shoff + (i + 1) * e_shentsize]
            if len(sh) < 64:
                break
            (name, typ, flags, addr, offset, size,
             link, _info, _align, entsize) = struct.unpack_from("<IIQQQQIIQQ", sh, 0)
            sections.append(
                {"name": name, "type": typ, "addr": addr, "offset": offset,
                 "size": size, "link": link, "entsize": entsize}
            )

    def read_dynsym(sec):
        entsize = sec["entsize"] or 24
        out = []
        for i in range(sec["size"] // entsize):
            pos = off + sec["offset"] + i * entsize
            st_name, st_info, st_other, st_shndx, st_value, st_size = struct.unpack_from(
                "<IBBHQQ", data, pos
            )
            out.append((st_name, st_info, st_shndx, st_value, st_size))
        return out

    def read_dynamic(seg):
        out = []
        entsize = 16
        for i in range(seg["size"] // entsize):
            pos = off + seg["offset"] + i * entsize
            d_tag, d_val = struct.unpack_from("<QQ", data, pos)
            if d_tag == 0:
                break
            out.append((d_tag, d_val))
        return out

    dynsym = next((s for s in sections if s["type"] == SHT_DYNSYM), None)
    dynamic = next((s for s in sections if s["type"] == SHT_DYNAMIC), None)

    syms = []
    if dynsym is not None:
        strtab = sections[dynsym["link"]] if dynsym["link"] < len(sections) else None
        strdata = (data[off + strtab["offset"] : off + strtab["offset"] + strtab["size"]]
                   if strtab else b"")
        for st_name, st_info, st_shndx, st_value, st_size in read_dynsym(dynsym):
            name = strdata[st_name : strdata.find(b"\x00", st_name)].decode("utf-8", "replace")
            syms.append((name, st_info, st_shndx, st_value, st_size))
    elif dynamic is not None:
        # stripped dump: rebuild from the dynamic segment (DT_STRTAB=5, DT_SYMTAB=6,
        # DT_STRSZ=10, DT_SYMENT=11). In raw PS4 dumps vaddr == file offset.
        d = dict(read_dynamic(dynamic))
        if 6 in d and 5 in d:
            strsz = d.get(10, 0)
            strdata = data[off + d[5] : off + d[5] + strsz]
            ent = d.get(11, 24)
            n = 0
            while True:
                pos = off + d[6] + n * ent
                st_name, st_info, st_other, st_shndx, st_value, st_size = struct.unpack_from(
                    "<IBBHQQ", data, pos
                )
                if st_name == 0 and st_value == 0 and st_shndx == 0:
                    break
                name = strdata[st_name : strdata.find(b"\x00", st_name)].decode("utf-8", "replace")
                syms.append((name, st_info, st_shndx, st_value, st_size))
                n += 1
                if n > 200000:
                    break
    return sections, syms


def load_module(path: str):
    data = Path(path).read_bytes()
    magic = data[:4]
    if magic not in (ELF_MAGIC, SELF_MAGIC):
        raise ValueError(f"{path}: neither ELF nor SELF (magic={magic!r})")
    _sections, syms = parse_elf(data)
    return syms


def cmd_exports(args):
    syms = load_module(args.file)
    defined = {}
    for name, info, shndx, value, size in syms:
        if name and shndx != SHN_UNDEF:
            typ = info & 0xF
            if typ in (1, 2):  # OBJECT or FUNC
                defined[name] = {"addr": value, "size": size,
                                 "type": "func" if typ == 2 else "obj"}
    if args.out:
        Path(args.out).write_text(json.dumps(
            {"file": args.file, "count": len(defined), "exports": defined}, indent=1))
        print(f"{args.file}: {len(defined)} exported symbols -> {args.out}")
    else:
        print(f"{args.file}: {len(defined)} exported symbols")
        for name in sorted(defined)[: int(args.preview)]:
            print(f"  0x{defined[name]['addr']:08x}  {name}")


def cmd_imports(args):
    syms = load_module(args.file)
    undef = sorted({name for name, info, shndx, *_ in syms
                    if name and shndx == SHN_UNDEF and (info & 0xF) == 2})
    if args.out:
        Path(args.out).write_text("\n".join(undef) + "\n")
        print(f"{args.file}: {len(undef)} imported functions -> {args.out}")
    else:
        print(f"{args.file}: {len(undef)} imported functions")
        for name in undef:
            print(f"  {name}")


def cmd_diff(args):
    a = json.loads(Path(args.old).read_text())["exports"]
    b = json.loads(Path(args.new).read_text())["exports"]
    added = sorted(set(b) - set(a))
    removed = sorted(set(a) - set(b))
    moved = {n: (a[n]["addr"], b[n]["addr"]) for n in set(a) & set(b)
             if a[n]["addr"] != b[n]["addr"]}
    print(f"old={args.old} ({len(a)} exports)  new={args.new} ({len(b)} exports)")
    print(f"added: {len(added)}   removed: {len(removed)}   moved: {len(moved)}")
    for n in added[: int(args.preview)]:
        print(f"  + 0x{b[n]['addr']:08x}  {n}")
    for n in removed[: int(args.preview)]:
        print(f"  -          {n}")
    if moved:
        sample = sorted(moved.items(), key=lambda kv: abs(kv[1][1] - kv[1][0]))[:5]
        for n, (oa, na) in sample:
            print(f"  ~ {n}: 0x{oa:x} -> 0x{na:x}")
        if args.out:
            Path(args.out).write_text(json.dumps(
                {"added": added, "removed": removed, "moved": moved}, indent=1))
            print(f"full diff -> {args.out}")


def cmd_check(args):
    exports = json.loads(Path(args.libkernel).read_text())["exports"]
    required = [l.strip() for l in Path(args.required).read_text().splitlines() if l.strip()]
    missing = [s for s in required if s not in exports]
    print(f"required: {len(required)}  available: {len(required) - len(missing)}  MISSING: {len(missing)}")
    for s in missing:
        print(f"  MISSING  {s}")
    if args.out:
        Path(args.out).write_text("\n".join(missing) + "\n")
        print(f"missing list -> {args.out}")
    return 1 if missing else 0


def main():
    ap = argparse.ArgumentParser(description=__doc__,
                                 formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)

    p = sub.add_parser("exports", help="dump a module's exported symbols to JSON")
    p.add_argument("file"); p.add_argument("-o", "--out"); p.add_argument("--preview", default=20)
    p.set_defaults(fn=cmd_exports)

    p = sub.add_parser("imports", help="list a binary's undefined (imported) functions")
    p.add_argument("file"); p.add_argument("-o", "--out")
    p.set_defaults(fn=cmd_imports)

    p = sub.add_parser("diff", help="compare two export maps")
    p.add_argument("old"); p.add_argument("new")
    p.add_argument("-o", "--out"); p.add_argument("--preview", default=15)
    p.set_defaults(fn=cmd_diff)

    p = sub.add_parser("check", help="verify required symbols against a libkernel export map")
    p.add_argument("required"); p.add_argument("libkernel"); p.add_argument("-o", "--out")
    p.set_defaults(fn=cmd_check)

    args = ap.parse_args()
    sys.exit(args.fn(args) or 0)


if __name__ == "__main__":
    main()
