use crate::model::Database;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginInfo {
    pub name: String,
    pub server: u32,
    pub level: u32,
    pub used_points: u32,
    pub bonus_points: u32,
    pub total_points: u32,
}
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, String> {
        let b = *self.bytes.get(self.at).ok_or("잘린 로그인 정보")?;
        self.at += 1;
        Ok(b)
    }
    fn count(&mut self, max: u32) -> Result<u32, String> {
        let mut n = 0;
        for shift in (0..35).step_by(7) {
            let b = self.byte()?;
            if shift == 28 && b > 15 {
                return Err("개수 오버플로".into());
            }
            n |= ((b & 127) as u32) << shift;
            if b & 128 == 0 {
                return if n <= max {
                    Ok(n)
                } else {
                    Err("개수 초과".into())
                };
            }
        }
        Err("잘못된 개수".into())
    }
    fn u16(&mut self) -> Result<u32, String> {
        Ok(self.byte()? as u32 | (self.byte()? as u32) << 8)
    }
    fn u32(&mut self) -> Result<u32, String> {
        let a = self.u16()?;
        let n = a | self.u16()? << 16;
        if n > i32::MAX as u32 {
            return Err("정수 범위 초과".into());
        }
        Ok(n)
    }
    fn points(&mut self) -> Result<[u32; 5], String> {
        if self.count(5)? != 5 {
            return Err("미확인 포인트 종류 수".into());
        }
        let mut result = [0; 5];
        for (i, v) in result.iter_mut().enumerate() {
            if self.byte()? as usize != i + 1 {
                return Err("미확인 포인트 종류 순서".into());
            }
            *v = self.u16()?;
        }
        Ok(result)
    }
    fn end(&self) -> Result<(), String> {
        if self.at == self.bytes.len() {
            Ok(())
        } else {
            Err("미확인 잔여 데이터".into())
        }
    }
}
pub fn used(bytes: &[u8]) -> Result<u32, String> {
    let mut r = Reader { bytes, at: 0 };
    let n = r.points()?[0];
    r.end()?;
    if n > 1050 {
        Err("포인트 범위 초과".into())
    } else {
        Ok(n)
    }
}
pub fn decode(bytes: &[u8], db: &Database) -> Result<LoginInfo, String> {
    if bytes.len() > 65536 {
        return Err("로그인 정보 크기 초과".into());
    }
    let mut r = Reader { bytes, at: 0 };
    if r.count(0x3fffff)? == 0 {
        return Err("로그인 개체 ID 오류".into());
    }
    let mut flags = [0; 5];
    for b in &mut flags {
        *b = r.byte()?;
    }
    // 첫 바이트의 필수 비트 의미는 확정되지 않아 사용자 요청으로 검사를 유보한다.
    // 나머지 구조 검증과 아래 flags[3]의 후행 목록 분기는 유지한다.
    // if flags[0] & 0x5f != 0x5f {
    //     return Err("미확인 로그인 필드 마스크".into());
    // }
    let len = r.count(71)?;
    if len < 2 {
        return Err("캐릭터 이름 길이 오류".into());
    }
    let name_bytes = (0..len).map(|_| r.byte()).collect::<Result<Vec<_>, _>>()?;
    let name = String::from_utf8(name_bytes).map_err(|_| "캐릭터 이름 인코딩 오류")?;
    if name.chars().any(char::is_control) {
        return Err("캐릭터 이름 오류".into());
    }
    let server = r.u16()?;
    let job = r.u32()?;
    let race = r.byte()?;
    let level = r.u32()?;
    let base = *db.level_points.get(&level).ok_or("미확인 레벨")?;
    if !((1001..=1021).contains(&server) || (2001..=2021).contains(&server))
        || !(1..=4096).contains(&job)
        || !(1..=2).contains(&race)
    {
        return Err("미확인 로그인 기본 정보".into());
    }
    let mut found = None;
    let mut matches = 0;
    for at in 0..bytes.len().saturating_sub(32) {
        if ![0, 1, 4, 7, 10, 13]
            .into_iter()
            .zip([5, 1, 2, 3, 4, 5])
            .all(|(i, v)| bytes[at + i] == v)
        {
            continue;
        }
        let candidate = (|| -> Result<LoginInfo, String> {
            let mut tail = Reader { bytes, at };
            let used = tail.points()?;
            let bonus = tail.points()?;
            if flags[3] & 0x10 != 0 {
                let count = tail.count(4096)?;
                for _ in 0..count * 8 {
                    tail.byte()?;
                }
            }
            let entries = tail.count(5)?;
            let mut kinds = BTreeSet::new();
            for _ in 0..entries {
                let kind = tail.u32()?;
                let value = tail.u32()?;
                if !(1..=5).contains(&kind) || !kinds.insert(kind) || value > 100000 {
                    return Err("로그인 후행 목록 오류".into());
                }
            }
            tail.end()?;
            let total = base + bonus[0];
            if used[0] > total || total > 1050 {
                return Err("로그인 포인트 범위 오류".into());
            }
            Ok(LoginInfo {
                name: name.clone(),
                server,
                level,
                used_points: used[0],
                bonus_points: bonus[0],
                total_points: total,
            })
        })();
        if let Ok(v) = candidate {
            matches += 1;
            found = Some(v)
        }
    }
    if matches != 1 {
        return Err("로그인 포인트 구조를 유일하게 확인할 수 없습니다.".into());
    }
    Ok(found.unwrap())
}
