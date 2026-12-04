import sys,glob,mido
for f in sorted(glob.glob(sys.argv[1]+'/*.mid')):
    m=mido.MidiFile(f); bad=0
    for t in m.tracks:
        on=set()
        for msg in t:
            if msg.type=='note_on' and msg.velocity: bad+=(msg.note in on); on.add(msg.note)
            elif msg.type=='note_off': bad+=(msg.note not in on); on.discard(msg.note)
        bad+=len(on)
    print(f.split('/')[-1], f'{m.length:.1f}s', len(m.tracks),'tracks, unpaired', bad)
