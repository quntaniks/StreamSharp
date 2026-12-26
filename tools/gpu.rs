use std::{
    ffi::{CString, c_void},
    ptr::{null, null_mut},
};
type Ptr = *mut c_void;
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LoadLibraryA(name: *const i8) -> Ptr;
    fn GetProcAddress(h: Ptr, name: *const i8) -> Ptr;
}
macro_rules! api{
 ($dll:literal; $(fn $f:ident($($arg:ident:$typ:ty),*)->i32;)+)=>{
 $(
 #[allow(non_snake_case)]
 unsafe fn $f($($arg:$typ),*)->i32{
 type Func=unsafe extern "system" fn($($typ),*)->i32;
 static FUN:std::sync::OnceLock<Func>=std::sync::OnceLock::new();
 let func=FUN.get_or_init(||unsafe{
 let lib=LoadLibraryA(concat!($dll,".dll\0").as_ptr().cast());assert!(!lib.is_null(),$dll);
 let p=GetProcAddress(lib,concat!(stringify!($f),"\0").as_ptr().cast());assert!(!p.is_null(),stringify!($f));
 std::mem::transmute::<Ptr,Func>(p)
 });
 unsafe{func($($arg),*)}
 }
 )+
 }
}
api! {"nvcuda";fn cuInit(flags:u32)->i32;
fn cuDeviceGetName(name:*mut u8,len:i32,dev:i32)->i32;
fn cuCtxCreate_v2(ctx:*mut Ptr,flags:u32,dev:i32)->i32;
fn cuModuleLoadData(module:*mut Ptr,data:*const u8)->i32;
fn cuModuleGetFunction(f:*mut Ptr,module:Ptr,name:*const i8)->i32;
fn cuMemAlloc_v2(p:*mut u64,size:usize)->i32;
fn cuMemsetD8_v2(p:u64,v:u8,size:usize)->i32;
fn cuMemcpyHtoD_v2(p:u64,data:*const f32,size:usize)->i32;
fn cuMemcpyDtoH_v2(data:*mut f32,p:u64,size:usize)->i32;
fn cuLaunchKernel(f:Ptr,bx:u32,by:u32,bz:u32,tx:u32,ty:u32,tz:u32,share:u32,stream:Ptr,args:*mut Ptr,extra:*mut Ptr)->i32;
fn cuCtxSynchronize()->i32;
}
api! {"nvrtc64_120_0";
 fn nvrtcCreateProgram(p:*mut Ptr,src:*const i8,name:*const i8,n:i32,h:*const Ptr,f:*const Ptr)->i32;
 fn nvrtcCompileProgram(p:Ptr,n:i32,opt:*const *const i8)->i32;
 fn nvrtcGetProgramLogSize(p:Ptr,n:*mut usize)->i32;
 fn nvrtcGetProgramLog(p:Ptr,s:*mut u8)->i32;
 fn nvrtcGetPTXSize(p:Ptr,n:*mut usize)->i32;
 fn nvrtcGetPTX(p:Ptr,s:*mut u8)->i32;
}
#[track_caller]
fn ok(code: i32) {
    assert_eq!(code, 0, "CUDA or NVRTC failure")
}
pub struct Device(Ptr);
#[derive(Clone, Copy)]
pub struct Kernel(Ptr);
impl Device {
    pub fn new(src: &str) -> Self {
        unsafe {
            ok(cuInit(0));
            let mut name = [0u8; 256];
            ok(cuDeviceGetName(name.as_mut_ptr(), 256, 0));
            let name = String::from_utf8_lossy(&name);
            println!("Training device: {}", name.trim_matches('\0'));
            assert!(name.contains("RTX 3070"));
            let mut ctx = null_mut();
            ok(cuCtxCreate_v2(&mut ctx, 4, 0));
            let mut p = null_mut();
            let src = CString::new(src).unwrap();
            ok(nvrtcCreateProgram(
                &mut p,
                src.as_ptr(),
                c"train.cu".as_ptr(),
                0,
                null(),
                null(),
            ));
            let options = [
                c"--gpu-architecture=compute_86".as_ptr(),
                c"--use_fast_math".as_ptr(),
            ];
            let code = nvrtcCompileProgram(p, 2, options.as_ptr());
            let mut n = 0;
            if code != 0 {
                nvrtcGetProgramLogSize(p, &mut n);
                let mut msg = vec![0; n];
                nvrtcGetProgramLog(p, msg.as_mut_ptr());
                panic!("{}", String::from_utf8_lossy(&msg))
            }
            ok(nvrtcGetPTXSize(p, &mut n));
            let mut ptx = vec![0; n];
            ok(nvrtcGetPTX(p, ptx.as_mut_ptr()));
            let mut m = null_mut();
            ok(cuModuleLoadData(&mut m, ptx.as_ptr()));
            Self(m)
        }
    }
    pub fn kernel(&self, name: &str) -> Kernel {
        unsafe {
            let mut f = null_mut();
            ok(cuModuleGetFunction(
                &mut f,
                self.0,
                CString::new(name).unwrap().as_ptr(),
            ));
            Kernel(f)
        }
    }
}
impl Kernel {
    pub fn run(self, blocks: usize, args: &mut [u64]) {
        let mut ptrs = [null_mut(); 16];
        for (i, x) in args.iter_mut().enumerate() {
            ptrs[i] = (x as *mut u64).cast()
        }
        unsafe {
            ok(cuLaunchKernel(
                self.0,
                blocks as u32,
                1,
                1,
                128,
                1,
                1,
                0,
                null_mut(),
                ptrs.as_mut_ptr(),
                null_mut(),
            ))
        }
    }
}
pub fn alloc(n: usize) -> u64 {
    unsafe {
        let mut p = 0;
        ok(cuMemAlloc_v2(&mut p, n * 4));
        ok(cuMemsetD8_v2(p, 0, n * 4));
        p
    }
}
pub fn write(p: u64, v: &[f32]) {
    unsafe { ok(cuMemcpyHtoD_v2(p, v.as_ptr(), v.len() * 4)) }
}
pub fn read(p: u64, n: usize) -> Vec<f32> {
    let mut v = vec![0.; n];
    unsafe { ok(cuMemcpyDtoH_v2(v.as_mut_ptr(), p, n * 4)) };
    v
}
pub fn sync() {
    unsafe { ok(cuCtxSynchronize()) }
}
