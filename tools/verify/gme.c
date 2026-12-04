#include <stdio.h>
#include <stdlib.h>
#include <gme/gme.h>
int main(int c,char**v){Music_Emu*e;gme_err_t r=gme_open_file(v[1],&e,22050);if(r){puts(r);return 1;}
 r=gme_start_track(e,0);if(r){puts(r);return 1;}
 int secs=atoi(v[3]);FILE*f=fopen(v[2],"wb");short b[2048];long n=0;gme_ignore_silence(e,1);
 while(n<22050L*secs){r=gme_play(e,2048,b);if(r){puts(r);return 1;}for(int i=0;i<2048;i+=2){short m=(b[i]+b[i+1])/2;fwrite(&m,2,1,f);}n+=1024;}
 fclose(f);if(gme_warning(e))printf("warning: %s\n",gme_warning(e));return 0;}
