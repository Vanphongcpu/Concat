use std::time::Instant;
fn wav(p:&str)->Vec<f32>{std::fs::read(p).unwrap()[44..].chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]]) as f32/32768.).collect()}
fn main(){
 let a:Vec<String>=std::env::args().collect();
 let vi=std::path::PathBuf::from(&a[2]);
 let files:Vec<String>=a[3..].to_vec();
 let emit=|f:&str,s:f64,w:Vec<(f64,String)>|{
  let j:serde_json::Value=serde_json::from_str(&std::fs::read_to_string(f.replace(".wav",".json")).unwrap()).unwrap();
  let texts:Vec<&str>=j["cau"].as_array().unwrap().iter().map(|c|c["raw"].as_str().unwrap()).collect();
  let gio=concat_host::script::timed(&texts,&w);
  let b=std::path::Path::new(f).file_stem().unwrap().to_str().unwrap().to_owned();
  std::fs::write(vi.join(format!("kq/{}{}-{}.json",a[1],std::env::var("TEN").unwrap_or_default(),b)),serde_json::json!({"giay":s,"tu":w,"gio":gio}).to_string()).unwrap();
  println!("{} {b}: {s:.1}s, {} tu",a[1],w.len());
 };
 if a[1]=="tiny"{
  let l=Instant::now(); let m=vi.join("tiny/src/models");
  let mut ms=tinyasr::Models::load_file(m.join("vi.tzf"),m.join("silero_vad.onnx")).unwrap();
  ms.set_threads(std::env::var("LUONG").ok().and_then(|v|v.parse().ok()).unwrap_or(4)); println!("nap {:.2}s {:?}",l.elapsed().as_secs_f64(),ms.langs());
  for f in &files{let s=Instant::now(); let x=wav(f); let mut r=tinyasr::Transcription::new(&ms,"vi",4).unwrap();
   if let Ok(g)=std::env::var("GOI"){let g=std::fs::read_to_string(g).unwrap(); let d:f32=std::env::var("DIEM").ok().and_then(|v|v.parse().ok()).unwrap_or(0.); if std::env::var("CUM").is_ok(){let p:Vec<&str>=g.lines().filter(|l|!l.is_empty()).collect(); r.set_context_phrases(&p,d)}else{r.set_context(&[(g.as_str(),1.0)],d)}} r.push(&x); r.finish(); let mut w=vec![]; for p in r{for q in p{w.push((q.start as f64,q.text));}}
   emit(f,s.elapsed().as_secs_f64(),w);}
 }else{
  println!("{:?}",concat_speech::transcribe::cpu_backend());
  let d=concat_host::dirs::AppDirs{config:vi.join("nha/config"),data:vi.join("nha/data")};
  let tr=concat_speech::transcribe::Transcriber::new();
  for f in &files{let n=wav(f).len() as f64/16000.; let s=Instant::now();
   let g=tr.transcribe(&d,&concat_speech::transcribe::TranscribeRequest{path:f.clone(),audio_stream:None,source_start:0.,window:n,model_id:"small".into(),language:Some("vi".into())},|_|{}).unwrap();
   let w=g.iter().flat_map(|s|&s.words).map(|w|(w.start,w.text.clone())).collect(); emit(f,s.elapsed().as_secs_f64(),w);}
 }
}
