pub const PASSAGES: &[&str] = &[
    "The quick brown fox jumps over the lazy dog. Pack my box with five dozen liquor jugs. How vexingly quick daft zebras jump.",
    "Programming is the art of telling another human being what one wants the computer to do. Code is read much more often than it is written.",
    "In the beginning the universe was created. This has made a lot of people very angry and been widely regarded as a bad move.",
    "Any sufficiently advanced technology is indistinguishable from magic. The only way to do great work is to love what you do.",
    "It was a bright cold day in April and the clocks were striking thirteen. The sky above the port was the color of television tuned to a dead channel.",
    "To be or not to be that is the question. Whether tis nobler in the mind to suffer the slings and arrows of outrageous fortune.",
    "Space is big. You just won't believe how vastly hugely mind-bogglingly big it is. I mean you may think it is a long way down the road to the chemist but that is just peanuts to space.",
    "The only thing we have to fear is fear itself. Ask not what your country can do for you ask what you can do for your country.",
    "I think therefore I am. The unexamined life is not worth living. Happiness depends upon ourselves. Knowing yourself is the beginning of all wisdom.",
    "Do not go gentle into that good night. Old age should burn and rave at close of day. Rage rage against the dying of the light.",
];

pub const NO_PUNCTUATION: &[&str] = &[
    "the quick brown fox jumps over the lazy dog pack my box with five dozen liquor jugs how vexingly quick daft zebras jump",
    "programming is the art of telling another human being what one wants the computer to do code is read much more often than it is written",
    "in the beginning the universe was created this has made a lot of people very angry and been widely regarded as a bad move",
    "any sufficiently advanced technology is indistinguishable from magic the only way to do great work is to love what you do",
    "space is big you just wont believe how vastly hugely mind bogglingly big it is i mean you may think it is a long way down the road to the chemist but that is just peanuts to space",
    "the only thing we have to fear is fear itself ask not what your country can do for you ask what you can do for your country",
    "i think therefore i am the unexamined life is not worth living happiness depends upon ourselves knowing yourself is the beginning of all wisdom",
    "do not go gentle into that good night old age should burn and rave at close of day rage rage against the dying of the light",
];

pub const CODE: &[&str] = &[
    "fn main() { let x: i32 = 42; println!(\"hello {}\", x); }",
    "for i in 0..10 { if i % 2 == 0 { vec.push(i); } }",
    "let result = match opt { Some(v) => v * 2, None => 0 };",
    "impl Display for Error { fn fmt(&self, f: &mut Formatter) -> Result { write!(f, \"{}\", self.msg) } }",
    "struct Config { host: String, port: u16, debug: bool }",
    "fn filter(items: &[i32]) -> Vec<i32> { items.iter().filter(|&&x| x > 0).copied().collect() }",
    "use std::collections::HashMap; let mut map = HashMap::new(); map.insert(\"key\", 42);",
    "if let Ok(file) = File::open(\"data.txt\") { let reader = BufReader::new(file); }",
];

pub fn get_passage(index: usize) -> &'static str {
    PASSAGES[index % PASSAGES.len()]
}

pub fn get_no_punctuation(index: usize) -> &'static str {
    NO_PUNCTUATION[index % NO_PUNCTUATION.len()]
}

pub fn get_code(index: usize) -> &'static str {
    CODE[index % CODE.len()]
}
