# Checking the console sounds and exports against independent players

Used for 0.2.0, 0.3.0 and 0.5.0 (latest results in the main README). In an empty work folder W:

1. `cargo run --release -p zeroaicomposer-core --example samples -- W/samples`
2. libgme: get the distribution's package (`pacman -Sp libgme`), unpack it in its own new folder, then
   `gcc -O2 gme.c -I<pkg>/usr/include -L<pkg>/usr/lib -lgme -o gmerender`
3. libretro cores (/usr/lib/libretro): `gcc -O2 -D_GNU_SOURCE -include unistd.h retro.c -ldl -o retrorender`
4. Render 24 s into W/ref/: `gme_{nes,gameboy,megadrive,mastersystem}.raw` from the `.nsf .gbs .vgm .sms.vgm`
   (`gmerender FILE OUT 24`), and `{nestopia,mesen}.raw` from the `.nes`, `{gambatte,sameboy}.raw` from the `.gb`
   (`retrorender CORE.so ROM OUT 24`).
5. `uv run --with numpy python3 -I compare.py W` and `uv run --with mido python3 -I midi.py W/samples`
