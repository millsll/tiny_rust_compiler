//  a simple rust compiler lexer
#[cfg(test)]
mod lexer_tests;

use std::str::Chars;

use TokenKind::*;
use LiteralKind::*;
pub use unicode_ident::UNICODE_VERSION;
use unicode_properties::UnicodeEmoji;

// Make sure that the Unicode version of the dependencies is the same.
const _: () = {
    let properties = unicode_properties::UNICODE_VERSION;
    let ident = unicode_ident::UNICODE_VERSION;

    if properties.0 != ident.0 as u64
        || properties.1 != ident.1 as u64
        || properties.2 != ident.2 as u64
    {
        panic!(
            "unicode-properties and unicode-ident must use the same Unicode version, \
            `unicode_properties::UNICODE_VERSION` and `unicode_ident::UNICODE_VERSION` are \
            different."
        );
    }
};

// Parsed token, only text result
#[derive(Debug)]
pub struct Token{
    pub kind: TokenKind,
    pub len: u32,
}

impl Token{
    fn new(kind: TokenKind, len:u32)->Token{
        Token{kind,len}
    }
}


// lexem types definition
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum TokenKind{
    // Line comment "// comment".
    LineComment{
        doc_style: Option<DocStyle>,
    },
    // Block comment "/* block comment*/"
    // Block comments can be recursive "/*/**/" is ileagel
    // it will be considered terminated, will results a parse error
    BlockComment{
        doc_style:Option<DocStyle>,
        terminated:bool,
    },
    Whitespace,
    Frontmatter{
        has_invalid_preceding_whitespace:bool,
        invalid_infostring:bool,
    },
    // An identifiler or keyword like 'continue'.
    Ident,
    // invalid indentifier cause contains emoji
    InvalidIdent,
    // raw indentifier lik 'r#ident'
    RawIdent,
    // unknown literal prifix, leagel: 123i32:i32 
    // ileagel foo#
    UnknownPrefix,
    // unknown prefix in a lifetime
    UnkownPrefixLifetime,
    // a raw lifetime
    RawLifetime,
    // Guarded string literal prefix: # or ##
    GuardedStrPrefix,
    // literals like 12u8 1.0e-40
    Literal{
        kind:LiteralKind,
        suffix_start:u32,
    },

    Lifetime{
        starts_with_number:bool,
    },

    // ;
    Semi,
    // ,
    Comma,
    // .
    Dot,
    // (
    OpenParen,
    // )
    CloseParen,
    // {
    OpenBrace,
    // }
    CloseBrace,
    // [
    OpenBracket,
    // ]
    CloseBracket,
    // @
    At,
    // #
    Pound,
    // ~
    Tilde,
    // ?
    Question,
    // :
    Colon,
    // $
    Dollar,
    // =
    Eq,
    // !
    Bang,
    // <
    Lt,
    // >
    Gt,
    // -
    Minus,
    // &
    And,
    // |
    Or,
    // +
    Plus,
    // *
    Star,
    // /
    Slash,
    // ^
    Caret,
    // %
    Percent,

    // Unknown token
    Unknown,

    // end of input
    Eof,
}

// docstyle
#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum DocStyle{
    Outer,
    Inner,
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum LiteralKind{
    // 12u8 0o100 0b120i99 if32
    Int {base:Base,empty_int:bool},
    Float {base:Base,empty_exponent:bool},
    Char {terminated:bool},
    Byte {terminated:bool},
    Str {terminated:bool},
    ByteStr {terminated:bool},
    CStr {terminated:bool},
    RawStr {n_hashes:Option<u8>},
    RawByteStr {n_hashes: Option<u8>},
    RawCStr {n_hashes: Option<u8>},
}

#[derive(Debug,Clone,Copy,PartialEq,Eq)]
pub enum RawStrError{
    // non # betwewn r and "
    InvalidStarter {bad_char:char},
    // not terminated eg r###"abcde"## expected #
    NoTerminator{expected:u32,found:u32,possible_terminator_offset:Option<u32>},
    // more than 255 #
    TooManyDelimiters{found:u32},
}

#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub enum Base{
    /// Literal starts with "0b"
    Binary = 2,
    /// Literal starts with "0o"
    Octal = 8,
    /// Literal dosen't contain a prefix
    Decimal = 10,
    /// Literal starts with "0x"
    Hexadecimal = 16,
}

pub fn strip_shebang(input: &str)->Option<usize>{
     if let Some(input_tail) = input.strip_prefix("#!") {
        // Ok, this is a shebang but if the next non-whitespace token is `[`,
        // then it may be valid Rust code, so consider it Rust code.
        let next_non_whitespace_token =
            tokenize(input_tail, FrontmatterAllowed::No).map(|tok| tok.kind).find(|tok| {
                !matches!(
                    tok,
                    TokenKind::Whitespace
                        | TokenKind::LineComment { doc_style: None }
                        | TokenKind::BlockComment { doc_style: None, .. }
                )
            });
        if next_non_whitespace_token != Some(TokenKind::OpenBracket) {
            // No other choice than to consider this a shebang.
            return Some(2 + input_tail.lines().next().unwrap_or_default().len());
        }
    }
    None
}

pub fn tokenize(
    input:&str,
    frontmatter_allowed:FrontmatterAllowed,
)->impl Iterator<Item=Token>{
    let mut cursor=Cursor::new(input,frontmatter_allowed);
    std::iter::from_fn(move||{
        let token=cursor.advance_token();
        if token.kind!=TokenKind::Eof{Some(token)}else {None}
    })
}

pub fn is_whitespace(c:char)->bool{
    matches!(
        c,
        | '\u{000A}'
        | '\u{000B}'
        | '\u{000C}'
        | '\u{000D}'
        | '\u{0085}'
        | '\u{2028}'
        | '\u{2029}'
        
        | '\u{200E}'
        | '\u{200F}'
        
        | '\u{0009}'
        | '\u{0020}'
    )
}

pub fn is_horizontal_whitespace(c:char)->bool{
    matches!(
        c,
        // Horizontal space characters
        '\u{0009}'
        |'\u{0020}'
    )
}

pub fn is_id_start(c:char)->bool{
    c=='_' || unicode_ident::is_xid_start(c)
}

// true if c is a valid and non first char of an indentifier
pub fn is_id_continue(c:char)->bool{
    unicode_ident::is_xid_continue(c)
}

pub enum FrontmatterAllowed{
    Yes,
    No,
}

// cursor 处理字符流输入，并提供token流输出
pub struct Cursor<'a>{
    len_remaining:usize,
    chars:Chars<'a>,
    pub(crate)frontmatter_allowed:FrontmatterAllowed,
    #[cfg(debug_assertions)]
    prev:char,
}

const EOF_CHAR: char = '\0';

impl<'a> Cursor<'a>{
    pub fn new(input:&'a str,frontmatter_allowed:FrontmatterAllowed)->Cursor<'a>{
        Cursor { len_remaining: input.len(),
            chars: input.chars(),
            frontmatter_allowed,
            #[cfg(debug_assertions)]
            prev: EOF_CHAR,
        }
    }

    pub fn as_str(&self)->&'a str{
        self.chars.as_str()
    }

    // loock back 1 char
    pub(crate) fn prev(&self)->char{
        #[cfg(debug_assertions)]
        {
            self.prev
        }
        #[cfg(not(debug_assertions))]
        {
            EOF_CHAR
        }
    }

    // look ahead 3 chars 
    pub fn first(&self)->char{
        self.chars.clone().next().unwrap_or(EOF_CHAR)
    }

    pub fn second(&self)->char{
        let mut iter=self.chars.clone();
        iter.next();
        iter.next().unwrap_or(EOF_CHAR)
    }

    pub fn third(&self)->char{
        let mut iter=self.chars.clone();
        iter.next();
        iter.next();
        iter.next().unwrap_or(EOF_CHAR)
    }
    
    pub(crate) fn is_eof(&self)->bool{
        self.chars.as_str().is_empty()
    }

    /// return the number of consumed symbols
    pub(crate) fn pos_within_token(&self)->u32{
        (self.len_remaining-self.chars.as_str().len())as u32
    }

    /// resets the number of bytes consumed to 0.
    pub(crate) fn reset_pos_within_token(&mut self){
        self.len_remaining=self.chars.as_str().len();
    }

    // 获取下一个字符
    pub(crate) fn bump(&mut self)->Option<char>{
        let c=self.chars.next()?;

        #[cfg(debug_assertions)]
        {
            self.prev=c;
        }
        Some(c)
    }

    // 移动n个bytes到新的substring
    pub(crate) fn bump_bytes(&mut self, n:usize){
        self.chars=self.as_str()[n..].chars();
    }

    // eats symbols while predicate return s true or till end 
    pub(crate)fn eat_while(&mut self,mut predicate:impl FnMut(char)->bool){
        // eg is_white_space if cur is whitespace skip til not whitespace 
        while predicate(self.first())&& !self.is_eof(){
            self.bump();
        }
    }

    // use memchr to paralle compare bytes, and jump to the target char
    pub(crate)fn eat_until(&mut self,byte:u8){
        self.chars=match memchr::memchr(byte,self.as_str().as_bytes()){
            Some(index)=>self.as_str()[index..].chars(),
            None => "".chars(),
        }
    }

    fn eat_identifier(&mut self){
        if !is_id_start(self.first()){
            return;
        }
        self.bump();
        self.eat_while(is_id_continue);
    }

    fn whitespace(&mut self)->TokenKind{
        debug_assert!(is_whitespace(self.prev()));
        self.eat_while(is_whitespace);
        Whitespace
    }

    fn raw_ident(&mut self)->TokenKind{
        debug_assert!(self.prev()=='r'&&self.first()=='#'&&is_id_start(self.second()));
        self.bump();
        self.eat_identifier();
        RawIdent
    }

    fn ident_or_unknown_prefix(&mut self)->TokenKind{
        debug_assert!(is_id_start(self.prev()));
        self.eat_while(is_id_continue);

        match self.first(){
            '#'|'"'|'\'' => UnknownPrefix,
            c if !c.is_ascii() && c.is_emoji_char() => self.invalid_ident(),
            _ => Ident,
        }
    }

    fn invalid_ident(&mut self)->TokenKind{
        self.eat_while(|c|{
            const ZERO_WIDTH_JOINER: char = '\u{200d}';
            is_id_continue(c)||(!c.is_ascii()&&c.is_emoji_char())|| c==ZERO_WIDTH_JOINER
        });
        InvalidIdent
    }

    fn c_or_byte_string(
        &mut self,
        mk_kind: fn(bool)->LiteralKind,
        mk_kind_raw: fn(Option<u8>)->LiteralKind,
        single_quoted: Option<fn(bool)->LiteralKind>,
    )-> TokenKind{
        match (self.first(),self.second(),single_quoted){
            ('\'',_,Some(single_quoted))=>{
                self.bump();
                let terminated=self.single_quoted_string();
                let suffix_start=self.pos_within_token();
                if terminated{
                    self.eat_literal_suffix();
                }
                let kind=single_quoted(terminated);
                Literal{kind,suffix_start}
            }
            ('"',_,_)=>{
                self.bump();
                let terminated=self.double_quoted_string();
                let suffix_start=self.pos_within_token();
                if terminated{
                    self.eat_literal_suffix();
                }
                let kind=mk_kind(terminated);
                Literal{kind,suffix_start}
            }
            // raw
            ('r','"',_)|('r','#',_)=>{
                self.bump();
                let res=self.raw_double_quoted_string(2);
                let suffix_start=self.pos_within_token();
                if res.is_ok(){
                    self.eat_literal_suffix();
                }
                let kind=mk_kind_raw(res.ok());
                Literal {kind,suffix_start}
            }
            _ => self.ident_or_unknown_prefix(),
        }
    }

    fn number(&mut self,first_digit:char)->LiteralKind{
        debug_assert!('0'<=self.prev()&& self.prev()<='9');
        //print!("match number\n");
        let mut base =Base::Decimal;
        if first_digit =='0'{
            match self.first(){
                'b' => {
                    base = Base::Binary;
                    self.bump();
                    if !self.eat_decimal_digits(){
                        return Int{base,empty_int:true};
                    }
                }
                'o'=>{
                    base =Base::Octal;
                    self.bump();
                    if!self.eat_decimal_digits(){
                        return Int{base,empty_int:true};
                    }
                }
                'x'=>{
                    base = Base::Hexadecimal;
                    self.bump();
                    if !self.eat_hexadecimal_digits(){
                        return Int{base, empty_int:true};
                    }
                }
                // not a base prefix
                '0'..='9'|'_'=>{
                    self.eat_decimal_digits();
                }
                // not a base and do nothing
                '.'|'e'|'E'=>{}
                // just 0
                _=>return Int{base,empty_int:false},
            }
        }
        else{
            // no base prefix
            self.eat_decimal_digits();
        }
        //println!("next char:{}\n",self.first());
        // 前面处理了前缀和数字
        match self.first(){
            // 数字可能紧跟field/method 或者range pattern
            // 0..2 12.foo() ...
            '.' if self.second()!='.'&&!is_id_start(self.second())=>{
                // .后可能紧跟内容
                //print!("found.");
                self.bump();
                let mut empty_exponent=false;
                if self.first().is_ascii_digit(){
                    self.eat_decimal_digits();
                    match self.first(){
                        // 1.2exx
                        'e'|'E'=>{
                            self.bump();
                            empty_exponent=!self.eat_float_exponent();
                        }
                        _ =>(),
                    }
                }
                Float{base,empty_exponent}
            }
            // 1exx 没有小数点
            'e'|'E'=>{
                self.bump();
                let empty_exponent=!self.eat_float_exponent();
                Float { base, empty_exponent }
            }
            _=>Int { base, empty_int: false },
        }
        //Int{base:Base::Binary,empty_int:false}
    }

    fn lifetime_or_char(&mut self)->TokenKind{
        debug_assert!(self.prev()=='\'');

        let can_be_a_lifetime= if self.second()=='\''{
            // not a lifetime
            false
        }else{
            // if the first symbol is valid of identifier it can be a lifetime
            // check if it's a number for a better error reporting 
            is_id_start(self.first())||self.first().is_ascii_digit()
        };

        if !can_be_a_lifetime{
            let terminated=self.single_quoted_string();
            let suffix_start=self.pos_within_token();
            if terminated{
                self.eat_literal_suffix();
            }
            let kind=Char{terminated};
            return Literal{kind,suffix_start};
        }

        if self.first()=='r'&&self.second()=='#'&& is_id_start(self.third()){
            self.bump();
            self.bump();
            self.bump();
            self.eat_while(is_id_continue);
            return RawLifetime;
        }

        // lifetime or a character literal longer than 1
        let starts_with_number=self.first().is_ascii_digit();
        self.bump();
        self.eat_while(is_id_continue);

        match self.first(){
            '\''=>{
                self.bump();
                let kind=Char{terminated:true};
                Literal{kind,suffix_start:self.pos_within_token()}
            }
            '#' if !starts_with_number=>UnkownPrefixLifetime,
            _=>Lifetime{starts_with_number},
        }

    }

    fn line_comment(&mut self)->TokenKind{
        // 确保是// 开头
        debug_assert!(self.prev()=='/'&&self.first()=='/');
        self.bump();

        let doc_style= match self.first(){
            // "//!" is an inner line comment
            '!'=>Some(DocStyle::Inner),
            // "////" more than 3 slashes is not a doc comment
            '/' if self.second()!='/'=>Some(DocStyle::Outer),
            _ =>None,
        };
        self.eat_until(b'\n');
        LineComment{doc_style}
    }

    fn block_comment(&mut self)->TokenKind{
        // ensuer start with /* 
        debug_assert!(self.prev()=='/'&&self.first()=='*');
        self.bump();

        let doc_style=match self.first(){
            '!'=>Some(DocStyle::Inner),
            // /***  not a doc comment  /**/ is not a doc comment
            '*' if !matches!(self.second(),'*'|'/')=>Some(DocStyle::Outer),
            _ =>None,
        };

        let mut depth=1usize;
        while let Some(c)=self.bump(){
            match c{
                // "*/"
                '/' if self.first()=='*'=>{
                    self.bump();
                    depth+=1;
                }
                // "*/"
                '*' if self.first()=='/'=>{
                    self.bump();
                    depth-=1;
                    if depth==0{
                        break;
                    }
                }
                _ =>(),
            }
        }
        BlockComment { doc_style, terminated: depth==0 }

    }

    // parses a token from input string
    pub fn advance_token(&mut self)->Token{
        let Some(first_char)=self.bump()else{
            return Token::new(TokenKind::Eof,0);
        };

        let token_kind = match first_char{
            c if matches!(self.frontmatter_allowed,FrontmatterAllowed::Yes)
                &&is_whitespace(c)=>
            {
                let mut last=first_char;
                // skip whitespace 
                while is_whitespace(self.first()) {
                    let Some(c)=self.bump() else{
                        break;
                    };
                    last=c;
                }
                if last!='\n'&&self.as_str().starts_with("---"){
                    self.bump();
                    self.frontmatter(true)
                }else{
                    Whitespace
                }
            },
            '-' if matches!(self.frontmatter_allowed,FrontmatterAllowed::Yes)
                && self.as_str().starts_with("--")=>
            {
                self.frontmatter(false)
            },
            // slash linecomment or block comment
            '/' => match self.first(){
                '/' => self.line_comment(),
                '*' => self.block_comment(),
                _ => Slash,
            }
            c if is_whitespace(c)=>self.whitespace(),

            // raw identifier raw string literal or identifier
            'r' =>match (self.first(),self.second()){
                // 检视前两个字符为# 和 identifier start
                ('#',c1)if is_id_start(c1)=>self.raw_ident(),
                // r#__, r"__"
                ('#',_) |('"',_)=>{
                    let res=self.raw_double_quoted_string(1);
                    let suffix_start=self.pos_within_token();
                    if res.is_ok(){
                        self.eat_literal_suffix();
                    }
                    let kind=RawStr{n_hashes:res.ok()};
                    Literal{kind,suffix_start}
                }
                _ => self.ident_or_unknown_prefix(),
            }
            
            // Byte literal, byte string literal, raw byte string literal or identifier
            'b' => self.c_or_byte_string(
                |terminated|ByteStr { terminated },
                |n_hashes|RawByteStr { n_hashes },
                Some(|terminated|Byte{terminated}),
            ),

            // c-string literal raw c-string literal or identifier
            'c'=>self.c_or_byte_string(
                |terminated|CStr{terminated},
                |n_hashes|RawCStr{n_hashes},
                None,
            ),

            // Identifier(should be checked after other variant that can start as identifier)
            c if is_id_start(c)=>self.ident_or_unknown_prefix(),

            // numeric literal
            c @'0'..='9'=>{
                let literal_kind=self.number(c);
                let suffix_start=self.pos_within_token();
                self.eat_literal_suffix();
                Literal{kind:literal_kind,suffix_start}
            }

            // Guarded string literal prefix: # or ##
            '#' if matches!(self.first(),'"'|'#')=>{
                self.bump();
                GuardedStrPrefix
            }

            // One symbol tokens
            ';'=>Semi,
            ','=>Comma,
            '.'=>Dot,
            '('=>OpenParen,
            ')'=>CloseParen,
            '{'=>OpenBrace,
            '}'=>CloseBrace,
            '['=>OpenBracket,
            ']'=>CloseBracket,
            '@'=>At,
            '#'=>Pound,
            '~'=>Tilde,
            '?'=>Question,
            ':'=>Colon,
            '$'=>Dollar,
            '='=>Eq,
            '!'=>Bang,
            '<'=>Lt,
            '>'=>Gt,
            '-'=>Minus,
            '&'=>And,
            '|'=>Or,
            '+'=>Plus,
            '*'=>Star,
            '^'=>Caret,
            '%'=>Percent,

            // Lifetime or character literal
            '\''=>self.lifetime_or_char(),

            // String literal
            '"'=>{
                let terminated=self.double_quoted_string();
                let suffix_start=self.pos_within_token();
                if terminated{
                    self.eat_literal_suffix();
                }
                let kind=Str{terminated};
                Literal{kind,suffix_start}
            }

            // Identifier starting with an emoji 
            c if !c.is_ascii()&&c.is_emoji_char()=>self.invalid_ident(),
            _ => Unknown,
        };

        if matches!(self.frontmatter_allowed,FrontmatterAllowed::Yes)
            &&!matches!(token_kind,WhiteSpace)
        {
            self.frontmatter_allowed=FrontmatterAllowed::No;
        }
        let res=Token::new(token_kind,self.pos_within_token());
        self.reset_pos_within_token();
        res
    }

    /// Given that one '-' was eaten eat the rest of the frontmatter
    fn frontmatter(&mut self,has_invalid_preceding_whitespace:bool)->TokenKind{
        debug_assert_eq!('-',self.prev());

        let pos=self.pos_within_token();
        self.eat_while(|c| c== '-');

        // one '-' is eaten by the caller
        let length_opening=self.pos_within_token()-pos+1;

        // must be ensured by caller 必须有三个---
        debug_assert!(length_opening>=3);

        // ---和 info string之间有whitespace
        self.eat_while(|ch| ch !='\n' && is_horizontal_whitespace(ch));

        // copied form eat identifier but allows '-' and . in info string 
        // to allow something like '---Cargo.toml' as a valid opener
        if is_id_start(self.first()){
            self.bump();
            self.eat_while(|c| is_id_continue(c)||c=='-'||c=='.');
        }

        self.eat_while(|ch| ch!='\n'&& is_horizontal_whitespace(ch));
        let invalid_infostring=self.first()!='\n';

        let mut found =false;
        let nl_fence_pattern =format!("\n{:-<1$}","",length_opening as usize);
        if let Some(closing)=self.as_str().find(&nl_fence_pattern){
            self.bump_bytes(closing + nl_fence_pattern.len());

            self.eat_until(b'\n');
            found = true;
        }

        if !found{
            let mut rest=self.as_str();
            let mut potential_closing=rest
                .find("\n---")
                .map(|x| x+1)
                .or_else(|| rest.find("\nuse "))
                .or_else(|| rest.find("\n//!"))
                .or_else(|| rest.find("\n#!["));

            if potential_closing.is_none() {
                // a less fortunate recovery if all else fails which finds any dashes preceded by whitespace
                // on a standalone line. Might be wrong.
                let mut base_index = 0;
                while let Some(closing) = rest.find("---") {
                    let preceding_chars_start = rest[..closing].rfind("\n").map_or(0, |i| i + 1);
                    if rest[preceding_chars_start..closing].chars().all(is_horizontal_whitespace) {
                        // candidate found
                        potential_closing = Some(closing + base_index);
                        break;
                    } else {
                        rest = &rest[closing + 3..];
                        base_index += closing + 3;
                    }
                }
            }

            if let Some(potential_closing) = potential_closing {
                // bump to the potential closing, and eat everything on that line.
                self.bump_bytes(potential_closing);
                self.eat_until(b'\n');
            } else {
                // eat everything. this will get reported as an unclosed frontmatter.
                self.eat_while(|_| true);
            }
        }

        Frontmatter { has_invalid_preceding_whitespace, invalid_infostring }
    }

    /// Eats single_quoted_string and returns true
    /// if string is terminated
    fn single_quoted_string(&mut self)->bool{
        debug_assert!(self.prev()=='\'');
        // 检查是否是单个字符 后一个为' 当前不为\ 
        if self.second()=='\''&& self.first()!='\\'{
            self.bump();
            self.bump();
            return true;
        }

        loop{
            match self.first() {
                // 遇到' 完成字符串
                '\''=>{
                    self.bump();
                    return true;
                }
                // 遇到/ 可能是注释开头，不对
                '/'=> break,
                // 遇到换行且没有引号兜住说明未关闭
                '\n' if self.second()!='\''=>break,
                // 遇到文件结束
                EOF_CHAR if self.is_eof()=>break,
                // 转义slash 看做一个字符
                '\\'=>{
                    self.bump();
                    self.bump();
                }
                _ =>{
                    self.bump();
                }
            }
        }
        // string 未结束
        false
    }

    /// Eates double quoted string and returns true
    /// if string is terminated
    fn double_quoted_string(&mut self)->bool{
        debug_assert!(self.prev()=='"');
        while let Some(c)=self.bump(){
            match c{
                '"'=>{
                    return true;
                }
                '\\' if self.first()=='\\'||self.first()=='"'=>{
                    self.bump();
                }
                _ =>(),
            }
        }
        false
    }

    // returns nhashes and an error
    fn raw_double_quoted_string(&mut self,prefix_len:u32)->Result<u8,RawStrError>{
        // 
        let n_hashes=self.raw_string_unvalidated(prefix_len)?;
        match u8::try_from(n_hashes){
            Ok(num)=>Ok(num),
            Err(_)=>Err(RawStrError::TooManyDelimiters { found: n_hashes }),
        }
    }

    fn raw_string_unvalidated(&mut self,prefix_len:u32)->Result<u32,RawStrError>{
        debug_assert!(self.prev()=='r');
        let start_pos=self.pos_within_token();
        let mut possible_terminator_offset=None;
        let mut max_hashes=0;

        // count opening #
        let mut eaten=0;
        while self.first()=='#'{
            eaten+=1;
            self.bump();
        }
        let n_start_hashes=eaten;

        // 检视#后string是否开始
        match self.bump(){
            Some('"')=>(),
            c=>{
                let c=c.unwrap_or(EOF_CHAR);
                return Err(RawStrError::InvalidStarter { bad_char: c });
            }
        }
        // 跳过string内容，然后找# 每找到一个# 检查是否是raw string 结束
        loop{
            self.eat_until(b'"');

            if self.is_eof(){
                return Err(RawStrError::NoTerminator { 
                    expected: n_start_hashes,
                    found: max_hashes,
                    possible_terminator_offset,
                });
            }

            // 吃一个close "
            self.bump();

            // 检查closeing #,需要等于 start_hashes
            let mut n_end_hashes=0;
            while self.first()=='#'&& n_end_hashes<n_start_hashes{
                n_end_hashes+=1;
                self.bump();
            }

            // 如果start==end 则匹配成功
            // 如果start!=end 则更新一下max_hashes和possible terminator offset 
            // 当前已走过的偏移量减去startpos(本方法开始时的偏移量)减去end_hashes数量加上prefix长度
            if n_end_hashes==n_start_hashes{
                return Ok(n_start_hashes);
            }else if n_end_hashes>max_hashes{
                // 追踪可能的terminators 以便给出提示：哪里可能有missing的terminator
                possible_terminator_offset=
                    Some(self.pos_within_token()-start_pos-n_end_hashes+prefix_len);
                max_hashes=n_end_hashes;
            }

        }
    }

    fn eat_decimal_digits(&mut self)->bool{
        let mut has_digits=false;
        loop{
            match self.first(){
                '_'=>{
                    self.bump();
                }
                '0'..='9'=>{
                    has_digits=true;
                    self.bump();
                }
                _ =>break,
            }
        }
        has_digits
    }

    fn eat_hexadecimal_digits(&mut self)->bool{
        let mut has_digits=false;
        loop{
            match self.first(){
                '_'=>{
                    self.bump();
                }
                '0'..='9'|'a'..='f'|'A'..='F'=>{
                    has_digits=true;
                    self.bump();
                }
                _=>break,
            }
        }
        has_digits
    }

    /// Eates the float exponent returns true if at least one digits was met
    fn eat_float_exponent(&mut self)->bool{
        debug_assert!(self.prev()=='e'||self.prev()=='E');
        if self.first()=='-'||self.first()=='+'{
            self.bump();
        }
        self.eat_decimal_digits()
    }

    fn eat_literal_suffix(&mut self){
        self.eat_identifier();
    }
}