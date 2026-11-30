# Daevanion Check 사용법

[Npcap](https://npcap.com/#download)이 설치된 Windows에서 사용합니다.

1. `daevanion_check.exe`를 실행한 뒤 캐릭터에 로그인합니다. 이미 접속 중이면 캐릭터 선택창에 갔다 돌아오세요.
2. 직업과 총 포인트를 읽어 목표를 자동 계산합니다. 위쪽 이동 띠에 진행률·계산 직업·포인트가 표시됩니다. 포인트가 부족하면 체크한 특수 칸을 최대한 담은 임시 보드를 계산합니다.
3. 트레이 아이콘 우클릭에서 게임과 같은 보드를 선택합니다. 계산 후 위쪽 띠에 현재 보드 이름이 표시됩니다.
4. 위쪽 띠로 이동하고 가장자리로 크기를 조절해 게임 보드에 맞춥니다. 칸 선택·취소는 직접 하세요.

- **청록 +**: 추가할 칸 / **빨강 ×**: 취소할 칸 / **초록**: 목표와 일치
- **최적화 계산…**: 조건 변경·수동 계산·설정 저장. 기본 필수 목록은 회피·다단 히트 저항을 해제한 상태입니다.
- **자동 목표 다시 계산**: 저장한 조건으로 재계산
- **종료**: 트레이 우클릭 → 종료

## 라이선스 및 출처

프로젝트 자체 작성 코드는 [0BSD](LICENSE.txt)로 배포합니다.
[GitHub 공개 소스](https://github.com/RVH0BoiPwzoW/aion2-daevanion-check/tree/main/source)

최적화 엔진 및 노드 효과 데이터 참고: 마몽[바바]의 [아이온2 데바니온 최적화 게시글](https://www.inven.co.kr/board/aion2/6444/2394) · [사이트](https://aion2-daevanion-optimizer.kaizero.dev/) · [원저장소](https://github.com/kaizero-dev/aion2-daevanion-optimizer).
기준 커밋은 `33ed0927ba041f083efe19b5ce455d51406bf4f8`이며, 원저장소 README는 "출처 표기 없이 수정 및 재배포 가능"으로 안내합니다. 연결성을 유지하는 경계 DP 계산 엔진을 Rust로 이식했습니다.

외부 라이브러리 및 클라이언트 데이터의 권리는 각 권리자에게 있으며, 0BSD 표기는 해당 외부 자료의 권리를 변경하지 않습니다.

<details>
<summary>외부 라이브러리 라이선스</summary>

아래 문구는 Rust 의존성에 적용되며, 프로젝트 자체 코드의 0BSD와 별개입니다.

<pre>
[libloading 0.8.9]


Copyright &#169; 2015, Simonas Kazlauskas

Permission to use, copy, modify, and/or distribute this software for any purpose with or without
fee is hereby granted, provided that the above copyright notice and this permission notice appear
in all copies.

THE SOFTWARE IS PROVIDED &quot;AS IS&quot; AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS
SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE
AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT,
NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF
THIS SOFTWARE.
</pre>

<pre>
[cfg-if 1.0.5]
Copyright (c) 2014 Alex Crichton

[itoa 1.0.19]


[lz4_flex 0.13.1]
The MIT License (MIT)

Copyright (c) 2020 Pascal Seitz

[memchr 2.8.3]
The MIT License (MIT)

Copyright (c) 2015 Andrew Gallant

[proc-macro2 1.0.107]


[quote 1.0.47]


[serde 1.0.229]


[serde_core 1.0.229]


[serde_derive 1.0.229]


[serde_json 1.0.154]


[syn 3.0.10]


[twox-hash 2.1.5]
The MIT License (MIT)

Copyright (c) 2015 Jake Goulding

[unicode-ident 1.0.27]


[zmij 1.0.23]


[Rust standard library 1.99.1]
Copyright (c) The Rust Project Contributors

Permission is hereby granted, free of charge, to any
person obtaining a copy of this software and associated
documentation files (the &quot;Software&quot;), to deal in the
Software without restriction, including without
limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of
the Software, and to permit persons to whom the Software
is furnished to do so, subject to the following
conditions:

The above copyright notice and this permission notice
shall be included in all copies or substantial portions
of the Software.

THE SOFTWARE IS PROVIDED &quot;AS IS&quot;, WITHOUT WARRANTY OF
ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED
TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A
PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT
SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR
IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
</pre>

<pre>
[windows-link 0.2.1]
MIT License

    Copyright (c) Microsoft Corporation.

[windows-sys 0.61.2]
MIT License

    Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
    of this software and associated documentation files (the &quot;Software&quot;), to deal
    in the Software without restriction, including without limitation the rights
    to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
    copies of the Software, and to permit persons to whom the Software is
    furnished to do so, subject to the following conditions:

    The above copyright notice and this permission notice shall be included in all
    copies or substantial portions of the Software.

    THE SOFTWARE IS PROVIDED &quot;AS IS&quot;, WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
    IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
    FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
    AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
    LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
    OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
    SOFTWARE
</pre>

<pre>
[unicode-ident Unicode data]

UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright &#169; 1991-2023 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the &quot;Data Files&quot;) or
software and any associated documentation (the &quot;Software&quot;) to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED &quot;AS IS&quot;, WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
</pre>

</details>
