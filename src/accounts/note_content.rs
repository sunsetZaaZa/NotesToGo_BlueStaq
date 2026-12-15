//! Restricted v1 document contract. No HTML rendering or external fetches.
use super::{BAD, Fault, Result, Value};
use pulldown_cmark::{Event, Options, Parser, Tag};
use serde_json::Map;
use std::collections::HashSet;

pub(super) const MAX_CONTENT: usize = 2 * 1024 * 1024;
const MAX_SEARCH: usize = 128 * 1024;
const INVALID: Fault = Fault(super::Status::UNPROCESSABLE_ENTITY, "INVALID_NOTE_CONTENT", "Invalid or unsupported note content or schema.",None);
const TOO_LARGE: Fault = Fault(super::Status::PAYLOAD_TOO_LARGE, "NOTE_TOO_LARGE", "Note content exceeds the size limit.",None);

// JSON objects are decoded once, rejecting duplicate keys even inside rich
// documents. The same checked Value is passed to PostgreSQL, never reparsed
// from an ambiguous input string.
struct StrictValue(Value);
impl<'de> serde::Deserialize<'de> for StrictValue {
    fn deserialize<D:serde::Deserializer<'de>>(d:D)->std::result::Result<Self,D::Error> {
        use serde::de::{Error,MapAccess,SeqAccess,Visitor};
        struct StrictVisitor;
        impl<'de> Visitor<'de> for StrictVisitor {
            type Value=StrictValue;
            fn expecting(&self,f:&mut std::fmt::Formatter<'_>)->std::fmt::Result {f.write_str("JSON without duplicate object keys")}
            fn visit_bool<E:Error>(self,v:bool)->std::result::Result<Self::Value,E>{Ok(StrictValue(Value::Bool(v)))}
            fn visit_i64<E:Error>(self,v:i64)->std::result::Result<Self::Value,E>{Ok(StrictValue(Value::from(v)))}
            fn visit_u64<E:Error>(self,v:u64)->std::result::Result<Self::Value,E>{Ok(StrictValue(Value::from(v)))}
            fn visit_f64<E:Error>(self,v:f64)->std::result::Result<Self::Value,E>{serde_json::Number::from_f64(v).map(|n|StrictValue(Value::Number(n))).ok_or_else(||E::custom("invalid number"))}
            fn visit_str<E:Error>(self,v:&str)->std::result::Result<Self::Value,E>{Ok(StrictValue(Value::String(v.to_owned())))}
            fn visit_string<E:Error>(self,v:String)->std::result::Result<Self::Value,E>{Ok(StrictValue(Value::String(v)))}
            fn visit_unit<E:Error>(self)->std::result::Result<Self::Value,E>{Ok(StrictValue(Value::Null))}
            fn visit_none<E:Error>(self)->std::result::Result<Self::Value,E>{Ok(StrictValue(Value::Null))}
            fn visit_seq<A:SeqAccess<'de>>(self,mut a:A)->std::result::Result<Self::Value,A::Error>{
                let mut values=Vec::new();while let Some(StrictValue(v))=a.next_element()? {values.push(v);}Ok(StrictValue(Value::Array(values)))
            }
            fn visit_map<A:MapAccess<'de>>(self,mut a:A)->std::result::Result<Self::Value,A::Error>{
                let mut values=Map::new();while let Some((key,StrictValue(v)))=a.next_entry::<String,StrictValue>()? {
                    if values.insert(key,v).is_some() {return Err(A::Error::custom("duplicate object key"));}
                }Ok(StrictValue(Value::Object(values)))
            }
        }
        d.deserialize_any(StrictVisitor)
    }
}
pub(super) fn strict_value<'de,D:serde::Deserializer<'de>>(d:D)->std::result::Result<Value,D::Error> {
    <StrictValue as serde::Deserialize>::deserialize(d).map(|v|v.0)
}
pub(super) fn strict_present<'de,D:serde::Deserializer<'de>>(d:D)->std::result::Result<Option<Value>,D::Error> {
    strict_value(d).map(Some)
}

fn object(v: &Value) -> Result<&Map<String, Value>> { v.as_object().ok_or(INVALID) }
fn keys(o: &Map<String, Value>, allowed: &[&str]) -> Result<()> {
    if o.keys().all(|k| allowed.contains(&k.as_str())) { Ok(()) } else { Err(INVALID) }
}
fn string(v: &Value) -> Result<&str> { v.as_str().filter(|s| !s.contains('\0')).ok_or(INVALID) }
fn bounded(v: &Value, n: usize) -> Result<&str> { string(v).and_then(|s| if s.len() <= n { Ok(s) } else { Err(INVALID) }) }
fn integer(v: &Value, lo: u64, hi: u64) -> Result<u64> { v.as_u64().filter(|x| (lo..=hi).contains(x)).ok_or(INVALID) }
fn one_of(v: &Value, allowed: &[&str]) -> Result<()> { if allowed.contains(&string(v)?) { Ok(()) } else { Err(INVALID) } }
fn color(v: &Value) -> Result<()> {
    let s=string(v)?;
    if s.len()==7 && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit) { Ok(()) } else { Err(INVALID) }
}
fn attachment_id(s:&str)->Result<super::Uuid> {
    let id=super::Uuid::parse_str(s).map_err(|_|INVALID)?;
    if id.to_string()!=s {return Err(INVALID);} Ok(id)
}
fn safe_link(s: &str) -> Result<()> {
    if s.is_empty() || s.len()>2048 || s.chars().any(|c| c.is_control() || c.is_whitespace() || c=='\\') { return Err(INVALID); }
    if s.starts_with('#') { return Ok(()); }
    if let Some(id)=s.strip_prefix("/notes/") { return super::Uuid::parse_str(id).map(|_|()).map_err(|_|INVALID); }
    let url=reqwest::Url::parse(s).map_err(|_|INVALID)?;
    if matches!(url.scheme(),"http"|"https") && url.host_str().is_some() && url.username().is_empty() && url.password().is_none() { return Ok(()); }
    if url.scheme()=="mailto" && !url.path().is_empty() && url.path().contains('@') { return Ok(()); }
    Err(INVALID)
}
fn append_search(out: &mut String, s: &str) {
    if out.len()>=MAX_SEARCH {return;}
    let mut end=s.len().min(MAX_SEARCH-out.len());
    while !s.is_char_boundary(end) {end-=1;}
    out.push_str(&s[..end]);
}
fn attrs(o: &Map<String,Value>, allowed: &[&str]) -> Result<()> {
    let Some(v)=o.get("attrs") else {return Ok(())};
    let a=object(v)?; keys(a,allowed)?;
    for (k,v) in a {
        match k.as_str() {
            "level"=>{integer(v,1,6)?;}, "start"=>{integer(v,1,1_000_000)?;},
            "checked"=>{v.as_bool().ok_or(INVALID)?;},
            "colspan"|"rowspan"=>{integer(v,1,128)?;},
            "colwidth"=>{if !v.is_null() {let widths=v.as_array().ok_or(INVALID)?; if widths.is_empty() || widths.len()>128 {return Err(INVALID);} for w in widths {integer(w,1,4096)?;}}},
            "textAlign"=>one_of(v,&["left","center","right","justify"])?,
            "language"=>{let s=bounded(v,64)?; if !s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_+-.#".contains(&b)) {return Err(INVALID);}},
            "href"=>safe_link(string(v)?)?, "color"|"backgroundColor"=>color(v)?,
            "fontFamily"=>one_of(v,&["serif","sans-serif","monospace","system-ui"])?,
            "fontSize"=>{integer(v,8,96)?;}, _=>return Err(INVALID),
        }
    }
    Ok(())
}
fn marks(v: &Value) -> Result<()> {
    let list=v.as_array().ok_or(INVALID)?;
    if list.len()>16 {return Err(INVALID);}
    let mut seen=HashSet::new();
    for mark in list {
        let o=object(mark)?; keys(o,&["type","attrs"])?;
        let t=string(o.get("type").ok_or(INVALID)?)?;
        if !seen.insert(t) {return Err(INVALID);}
        match t {
            "bold"|"italic"|"underline"|"strike"|"code"|"subscript"|"superscript"=>attrs(o,&[])?,
            "link"=>{attrs(o,&["href"])?; if o.get("attrs").and_then(|a|a.get("href")).is_none() {return Err(INVALID);}},
            "textStyle"=>attrs(o,&["color","fontFamily","fontSize"] )?,
            "highlight"=>attrs(o,&["color","backgroundColor"] )?,
            _=>return Err(INVALID),
        }
    }
    if seen.contains("subscript") && seen.contains("superscript") {return Err(INVALID);}
    Ok(())
}
fn span(cell:&Value,key:&str)->Result<usize> {
    match cell.get("attrs").and_then(|a|a.get(key)) {Some(v)=>Ok(integer(v,1,128)? as usize),None=>Ok(1)}
}
fn table_shape(rows:&[Value])->Result<()> {
    if rows.is_empty() || rows.len()>128 {return Err(INVALID);}
    let mut occupied=vec![[false;128];rows.len()];
    let mut width=None;
    for (y,row) in rows.iter().enumerate() {
        let cells=row.get("content").and_then(Value::as_array).ok_or(INVALID)?;
        let mut x=0;
        for cell in cells {
            while x<128 && occupied[y][x] {x+=1;}
            let w=span(cell,"colspan")?; let h=span(cell,"rowspan")?;
            if x+w>128 || y+h>rows.len() {return Err(INVALID);}
            if let Some(widths)=cell.get("attrs").and_then(|a|a.get("colwidth")).and_then(Value::as_array) {if widths.len()!=w {return Err(INVALID);}}
            for line in occupied.iter_mut().skip(y).take(h) {
                for slot in line.iter_mut().skip(x).take(w) {if *slot {return Err(INVALID);} *slot=true;}
            }
            x+=w;
        }
        let used=occupied[y].iter().rposition(|x|*x).map(|x|x+1).ok_or(INVALID)?;
        if occupied[y][..used].iter().any(|x|!*x) || width.is_some_and(|w|w!=used) {return Err(INVALID);}
        width=Some(used);
    }
    Ok(())
}
fn block(t:&str)->bool {matches!(t,"paragraph"|"heading"|"bulletList"|"orderedList"|"taskList"|"blockquote"|"codeBlock"|"horizontalRule"|"table"|"image"|"attachment")}
fn legal(parent:&str,child:&str)->bool {
    match parent {
        ""=>child=="doc", "doc"|"blockquote"|"tableCell"|"tableHeader"=>block(child),
        "paragraph"|"heading"=>matches!(child,"text"|"hardBreak"|"attachment"|"image"), "codeBlock"=>child=="text",
        "bulletList"|"orderedList"=>child=="listItem", "taskList"=>child=="taskItem",
        "listItem"|"taskItem"=>block(child), "table"=>child=="tableRow", "tableRow"=>matches!(child,"tableCell"|"tableHeader"), _=>false,
    }
}
fn node(v:&Value,parent:&str,depth:usize,count:&mut usize,out:&mut String)->Result<()> {
    *count+=1; if depth>32 || *count>20_000 {return Err(INVALID);}
    let o=object(v)?; let t=string(o.get("type").ok_or(INVALID)?)?;
    if !legal(parent,t) {return Err(INVALID);}
    if t=="text" {
        keys(o,&["type","text","marks"])?;
        let s=string(o.get("text").ok_or(INVALID)?)?; if s.is_empty() {return Err(INVALID);}
        if let Some(m)=o.get("marks") {if parent=="codeBlock" {return Err(INVALID);} marks(m)?;}
        append_search(out,s); return Ok(());
    }
    if matches!(t,"attachment"|"image") {
        keys(o,&["type","attrs"])?;
        let a=object(o.get("attrs").ok_or(INVALID)?)?;keys(a,&["id","alt"])?;
        attachment_id(string(a.get("id").ok_or(INVALID)?)?)?;
        if let Some(alt)=a.get("alt"){append_search(out,bounded(alt,512)?);}
        return Ok(());
    }
    keys(o,&["type","attrs","content"])?;
    let allowed=match t {"paragraph"=>&["textAlign"][..],"heading"=>&["level","textAlign"],"orderedList"=>&["start"],"taskItem"=>&["checked"],"codeBlock"=>&["language"],"tableCell"|"tableHeader"=>&["rowspan","colspan","colwidth"],_=>&[]};
    attrs(o,allowed)?;
    if (t=="heading" && o.get("attrs").and_then(|a|a.get("level")).is_none()) || (t=="taskItem" && o.get("attrs").and_then(|a|a.get("checked")).is_none()) {return Err(INVALID);}
    if matches!(t,"hardBreak"|"horizontalRule") {if o.contains_key("content") {return Err(INVALID);} append_search(out,"\n");return Ok(());}
    let children=match o.get("content") {Some(v)=>v.as_array().ok_or(INVALID)?.as_slice(),None=>&[]};
    if children.is_empty() && !matches!(t,"doc"|"paragraph"|"heading"|"codeBlock"|"tableRow") {return Err(INVALID);}
    if t=="doc" && !o.contains_key("content") {return Err(INVALID);}
    if matches!(t,"listItem"|"taskItem") && children.first().and_then(|c|c.get("type")).and_then(Value::as_str)!=Some("paragraph") {return Err(INVALID);}
    if t=="table" {table_shape(children)?;}
    for child in children {node(child,t,depth+1,count,out)?;}
    if block(t)||matches!(t,"listItem"|"taskItem"|"tableCell"|"tableHeader"|"tableRow") {append_search(out,"\n");}
    Ok(())
}

pub(super) fn validate(format:&str, schema:i32, content:&Value)->Result<String> {
    if schema!=1 {return Err(INVALID);}
    if serde_json::to_vec(content).map_err(|_|BAD)?.len()>MAX_CONTENT {return Err(TOO_LARGE);}
    let mut out=String::new();
    match format {
        "plain_text"|"markdown"=>{
            let o=object(content)?;keys(o,&["text"])?;let s=string(o.get("text").ok_or(INVALID)?)?;
            if format=="plain_text" {append_search(&mut out,s);} else {
                let options=Options::ENABLE_TABLES|Options::ENABLE_TASKLISTS|Options::ENABLE_STRIKETHROUGH;
                for event in Parser::new_ext(s,options) {
                    match event {
                        Event::Start(Tag::Link{dest_url,..})|Event::Start(Tag::Image{dest_url,..})=>{
                            if let Some(id)=dest_url.strip_prefix("attachment:") {
                                attachment_id(id)?;
                                // SQL snapshots recognize only canonical literal tokens, not an
                                // entity/escape decoded by the Markdown parser.
                                if !s.contains(&*dest_url){return Err(INVALID);}
                            } else {safe_link(&dest_url)?;}
                        },
                        Event::Text(s)|Event::Code(s)=>append_search(&mut out,&s),
                        Event::End(_)|Event::SoftBreak|Event::HardBreak|Event::Rule=>append_search(&mut out," "),
                        // Raw HTML is retained in source, never rendered or indexed.
                        _=>{},
                    }
                }
            }
        },
        "rich_text"=>node(content,"",1,&mut 0,&mut out)?,
        _=>return Err(INVALID),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test] fn duplicate_keys_rejected() {
        assert!(serde_json::from_str::<StrictValue>(r#"{"content":{"type":"doc","type":"paragraph"}}"#).is_err());
        assert!(serde_json::from_str::<StrictValue>(r#"{"attrs":{"level":1},"content":[null,true,"text"]}"#).is_ok());
    }
    #[test] fn text_and_markdown_preserve_source() {
        let v=json!({"text":"  世界\n\n**bold** `code`\n- [x] task\n"});
        assert_eq!(validate("plain_text",1,&v).unwrap(),v["text"].as_str().unwrap());
        let s=validate("markdown",1,&v).unwrap(); assert!(s.contains("世界") && s.contains("bold") && s.contains("task") && !s.contains("**"));
        assert!(validate("markdown",1,&json!({"text":"[bad](javascript:alert%281%29)"})).is_err());
    }
    #[test] fn rich_structure_and_limits() {
        let v=json!({"type":"doc","content":[{"type":"heading","attrs":{"level":2},"content":[{"type":"text","text":"世界","marks":[{"type":"bold"}]}]},{"type":"paragraph","content":[{"type":"text","text":" test"}]}]});
        assert!(validate("rich_text",1,&v).unwrap().contains("世界"));
        assert!(validate("rich_text",2,&v).is_err());
        assert!(validate("rich_text",1,&json!({"type":"doc","content":[{"type":"image","attrs":{"src":"https://example.com"}}]})).is_err());
        assert!(validate("plain_text",1,&json!({"text":"x","extra":true})).is_err());
        assert!(validate("plain_text",1,&json!({"text":"x".repeat(MAX_CONTENT)})).is_err());
        let mut deep=json!({"type":"paragraph"}); for _ in 0..32 {deep=json!({"type":"blockquote","content":[deep]});}
        assert!(validate("rich_text",1,&json!({"type":"doc","content":[deep]})).is_err());
    }
    #[test] fn tables_and_lists() {
        let cell=|text:&str|json!({"type":"tableCell","content":[{"type":"paragraph","content":[{"type":"text","text":text}]}]});
        let row=|cells:Vec<Value>|json!({"type":"tableRow","content":cells});
        let doc=|rows:Vec<Value>|json!({"type":"doc","content":[{"type":"table","content":rows}]});
        assert!(validate("rich_text",1,&doc(vec![row(vec![cell("a"),cell("b")]),row(vec![cell("c"),cell("d")])])).is_ok());
        assert!(validate("rich_text",1,&doc(vec![row(vec![cell("a"),cell("b")]),row(vec![cell("c")])])).is_err());
        assert!(validate("rich_text",1,&json!({"type":"doc","content":[{"type":"taskList","content":[{"type":"taskItem","attrs":{"checked":true},"content":[{"type":"paragraph"}]}]}]})).is_ok());
    }
}
