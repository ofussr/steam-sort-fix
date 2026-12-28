"""Synthetic Steam fixtures only. Optional local parity check with an external v3."""
import json
from pathlib import Path
import struct
import sys

FILES = ['cloud-storage-namespace-3.json', 'cloud-storage-namespace-3.modified.json',
         'cloud-storage-namespaces.json']
TITLES = ['The Long Road', 'Die Young', 'The Signal', 'A New Day', 'Das Boot',
          'An Adventure', 'Den of Wolves', 'Einem Freund', 'The DLC', 'Ordinary',
          'The Last Dawn', 'Der Morgen', 'Eine Reise', 'Die Siedler', 'A   ', 'The The End']
TYPES = ['game','demo','game','application','music','tool','game','demo','dlc']
KEYS = ['appinfo','common','type','name','extra']

def ints(*nums):
    return struct.pack('<'+'I'*len(nums), *nums)

def make(root, version, size):
    cache = root/'appcache'
    library = cache/'librarycache'
    library.mkdir(parents=True)
    records = bytearray()
    index = bytearray()
    strings = b''.join(k.encode()+b'\0' for k in KEYS)
    def key(k):
        return ints(k) if version >= 41 else KEYS[k].encode()+b'\0'
    for i in range(size):
        aid = i+1
        if i == 0:
            (library/str(aid)).mkdir()
        else:
            (library/f'{aid}_icon.jpg').touch()
        title = TITLES[i] if i<len(TITLES) else f'The Journey {aid}'
        kind = TYPES[i] if i<len(TYPES) else 'game'
        body = (b'\0'+key(0)+b'\0'+key(1)+b'\1'+key(2)+kind.encode()+b'\0'
                +b'\1'+key(3)+title.encode()+b'\0\x08\x02'+key(4)+ints(12)+b'\x08\x0b')
        if version == 42:
            index += ints(aid,len(records),20+len(body),2)+b'ab'
            records += bytes(20)+body
        else:
            entry = bytes(40 if version==39 else 60)+body
            records += ints(aid,len(entry))+entry
    header = ints(0x07564400+version,1)
    if version == 42:
        (cache/'appinfo').mkdir()
        dest = cache/'appinfo/appinfo_0.vdf'
        raw = (header+bytes(8)+ints(size,len(index),len(KEYS),len(strings),len(records))
               +bytes(8)+index+strings+records)
    else:
        dest = cache/'appinfo.vdf'
        records += ints(0)
        raw = header+records
        if version==41:
            raw = header+struct.pack('<Q',16+len(records))+records+ints(len(KEYS))+strings
    dest.write_bytes(raw)
    data = [['1',dict(key='1',value='{"collections":["abc"],"other":7}',version='5',extra=True)],
            ['3',dict(key='3',value='{"sa":"My order"}',version='8')]]
    for account in ('101','202'):
        cloud = root/'userdata'/account/'config/cloudstorage'
        cloud.mkdir(parents=True)
        for name,obj in zip(FILES,[data,['1'],[['3','4'],['4','32']]]):
            (cloud/name).write_text(json.dumps(obj))
    return dest, data

if __name__=='__main__':
    path,entries=make(Path(sys.argv[1]),int(sys.argv[2]),int(sys.argv[3]))
    if len(sys.argv)>4:
        import runpy
        v3=runpy.run_path(sys.argv[4])
        found=dict(v3['metadata'](path,set(range(1,int(sys.argv[3])+1))))
        changes,counts,skipped,_=v3['plan_changes'](found,dict(entries))
        print(json.dumps([changes,list(counts.values()),skipped]))
