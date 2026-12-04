#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdint.h>
#include <stdbool.h>
struct info{const char*name,*version,*ext;bool fullpath,block;};
struct game{const char*path;const void*data;size_t size;const char*meta;};
struct geom{unsigned a,b,c,d;float e;};struct timing{double fps,rate;};struct av{struct geom g;struct timing t;};
static FILE*out;static long frames;
static bool env(unsigned cmd,void*d){ if(cmd==10) return true; if(cmd==9||cmd==31){*(const char**)d="/tmp";return true;} if(cmd==3){*(bool*)d=true;return true;} return false;}
static void video(const void*d,unsigned w,unsigned h,size_t p){}
static void one(int16_t l,int16_t r){int16_t m=(l+r)/2;fwrite(&m,2,1,out);frames++;}
static size_t batch(const int16_t*d,size_t n){for(size_t i=0;i<n;i++)one(d[2*i],d[2*i+1]);return n;}
static void poll(void){} static int16_t state(unsigned a,unsigned b,unsigned c,unsigned d){return 0;}
int main(int c,char**v){void*h=dlopen(v[1],RTLD_NOW);if(!h){puts(dlerror());return 1;}
#define F(n) void*n=dlsym(h,"retro_" #n)
 F(set_environment);F(set_video_refresh);F(set_audio_sample);F(set_audio_sample_batch);F(set_input_poll);F(set_input_state);F(init);F(load_game);F(get_system_av_info);F(run);F(get_system_info);
 ((void(*)(void*))set_environment)(env);((void(*)(void))init)();
 ((void(*)(void*))set_video_refresh)(video);((void(*)(void*))set_audio_sample)(one);((void(*)(void*))set_audio_sample_batch)(batch);((void(*)(void*))set_input_poll)(poll);((void(*)(void*))set_input_state)(state);
 struct info in;((void(*)(struct info*))get_system_info)(&in);
 FILE*f=fopen(v[2],"rb");fseek(f,0,SEEK_END);long n=ftell(f);rewind(f);void*data=malloc(n);fread(data,1,n,f);fclose(f);
 struct game g={v[2],data,n,0};out=fopen(v[3],"wb");
 if(!((bool(*)(struct game*))load_game)(&g)){puts("load failed");return 1;}
 struct av a;((void(*)(struct av*))get_system_av_info)(&a);
 int secs=atoi(v[4]);for(long i=0;i<(long)(secs*a.t.fps);i++)((void(*)(void))run)();
 fclose(out);printf("%s %.0f Hz fps %.2f frames %ld\n",in.name,a.t.rate,a.t.fps,frames);fflush(stdout);_exit(0);}
