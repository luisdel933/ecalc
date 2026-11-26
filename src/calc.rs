//! Evaluador de expresiones para la calculadora de eCalc.
//! Operadores: + - * / ^ ( )   Funciones: sqrt abs sin cos tan asin acos atan
//! ln log exp deg rad par(a,b,..)   Constantes: pi e ans
//! Sufijos numéricos: k M G u n p  (ej. 4.7k, 10u)

struct Parser {
    c: Vec<char>,
    i: usize,
    ans: f64,
}

pub fn eval(src: &str, ans: f64) -> Result<f64, String> {
    let mut p = Parser {
        c: src.chars().collect(),
        i: 0,
        ans,
    };
    let v = p.expr()?;
    p.ws();
    if p.i < p.c.len() {
        return Err(format!("Carácter inesperado '{}'", p.c[p.i]));
    }
    if !v.is_finite() {
        return Err("Resultado no finito (¿división por cero?)".into());
    }
    Ok(v)
}

impl Parser {
    fn ws(&mut self) {
        while self.i < self.c.len() && self.c[self.i].is_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&mut self) -> Option<char> {
        self.ws();
        self.c.get(self.i).copied()
    }
    fn expr(&mut self) -> Result<f64, String> {
        let mut v = self.term()?;
        loop {
            match self.peek() {
                Some('+') => {
                    self.i += 1;
                    v += self.term()?;
                }
                Some('-') => {
                    self.i += 1;
                    v -= self.term()?;
                }
                _ => break,
            }
        }
        Ok(v)
    }
    fn term(&mut self) -> Result<f64, String> {
        let mut v = self.unary()?;
        loop {
            match self.peek() {
                Some('*') => {
                    self.i += 1;
                    v *= self.unary()?;
                }
                Some('/') => {
                    self.i += 1;
                    v /= self.unary()?;
                }
                _ => break,
            }
        }
        Ok(v)
    }
    fn unary(&mut self) -> Result<f64, String> {
        match self.peek() {
            Some('-') => {
                self.i += 1;
                Ok(-self.unary()?)
            }
            Some('+') => {
                self.i += 1;
                self.unary()
            }
            _ => self.pow(),
        }
    }
    fn pow(&mut self) -> Result<f64, String> {
        let b = self.atom()?;
        if self.peek() == Some('^') {
            self.i += 1;
            let e = self.unary()?;
            return Ok(b.powf(e));
        }
        Ok(b)
    }
    fn atom(&mut self) -> Result<f64, String> {
        match self.peek() {
            None => Err("Expresión incompleta".into()),
            Some('(') => {
                self.i += 1;
                let v = self.expr()?;
                if self.peek() != Some(')') {
                    return Err("Falta ')'".into());
                }
                self.i += 1;
                Ok(v)
            }
            Some(c) if c.is_ascii_digit() || c == '.' => self.number(),
            Some(c) if c.is_alphabetic() => self.ident(),
            Some(c) => Err(format!("Carácter inesperado '{c}'")),
        }
    }
    fn number(&mut self) -> Result<f64, String> {
        let st = self.i;
        while self.i < self.c.len() && (self.c[self.i].is_ascii_digit() || self.c[self.i] == '.') {
            self.i += 1;
        }
        if matches!(self.c.get(self.i), Some('e') | Some('E')) {
            let mut j = self.i + 1;
            if matches!(self.c.get(j), Some('+') | Some('-')) {
                j += 1;
            }
            if self.c.get(j).map_or(false, |d| d.is_ascii_digit()) {
                self.i = j;
                while self.i < self.c.len() && self.c[self.i].is_ascii_digit() {
                    self.i += 1;
                }
            }
        }
        let s: String = self.c[st..self.i].iter().collect();
        let mut v: f64 = s.parse().map_err(|_| format!("Número inválido '{s}'"))?;
        if let Some(&ch) = self.c.get(self.i) {
            let alone = !self.c.get(self.i + 1).map_or(false, |n| n.is_alphanumeric());
            if alone {
                let m = match ch {
                    'k' => Some(1e3),
                    'M' => Some(1e6),
                    'G' => Some(1e9),
                    'u' | 'µ' => Some(1e-6),
                    'n' => Some(1e-9),
                    'p' => Some(1e-12),
                    _ => None,
                };
                if let Some(m) = m {
                    v *= m;
                    self.i += 1;
                }
            }
        }
        Ok(v)
    }
    fn ident(&mut self) -> Result<f64, String> {
        let st = self.i;
        while self.i < self.c.len() && (self.c[self.i].is_alphanumeric() || self.c[self.i] == '_') {
            self.i += 1;
        }
        let name: String = self.c[st..self.i].iter().collect::<String>().to_lowercase();
        if self.peek() == Some('(') {
            self.i += 1;
            let mut args = Vec::new();
            if self.peek() == Some(')') {
                self.i += 1;
            } else {
                loop {
                    args.push(self.expr()?);
                    match self.peek() {
                        Some(',') => self.i += 1,
                        Some(')') => {
                            self.i += 1;
                            break;
                        }
                        _ => return Err("Falta ')' en la función".into()),
                    }
                }
            }
            return call(&name, &args);
        }
        match name.as_str() {
            "pi" => Ok(std::f64::consts::PI),
            "e" => Ok(std::f64::consts::E),
            "ans" => Ok(self.ans),
            _ => Err(format!("Nombre desconocido '{name}'")),
        }
    }
}

fn call(name: &str, a: &[f64]) -> Result<f64, String> {
    if name == "par" {
        if a.len() < 2 {
            return Err("par() necesita al menos 2 argumentos".into());
        }
        let s: f64 = a.iter().map(|x| 1.0 / x).sum();
        return Ok(1.0 / s);
    }
    if a.len() != 1 {
        return Err(format!("{name}() necesita 1 argumento"));
    }
    let x = a[0];
    Ok(match name {
        "sqrt" => x.sqrt(),
        "abs" => x.abs(),
        "sin" => x.sin(),
        "cos" => x.cos(),
        "tan" => x.tan(),
        "asin" => x.asin(),
        "acos" => x.acos(),
        "atan" => x.atan(),
        "ln" => x.ln(),
        "log" => x.log10(),
        "exp" => x.exp(),
        "deg" => x.to_degrees(),
        "rad" => x.to_radians(),
        _ => return Err(format!("Función desconocida '{name}'")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn basico() {
        assert_eq!(eval("1+2*3", 0.0).unwrap(), 7.0);
        assert_eq!(eval("2^3^2", 0.0).unwrap(), 512.0);
        assert_eq!(eval("-2^2", 0.0).unwrap(), -4.0);
        assert_eq!(eval("4.7k*2", 0.0).unwrap(), 9400.0);
        assert!((eval("par(100,100)", 0.0).unwrap() - 50.0).abs() < 1e-12);
        assert_eq!(eval("ans*2", 5.0).unwrap(), 10.0);
        assert!(eval("1/0", 0.0).is_err());
        assert!(eval("(1+2", 0.0).is_err());
    }
}
