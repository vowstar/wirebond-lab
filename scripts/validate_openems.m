% One independent air/PEC test case per invocation. Use a fresh output path.
% Arguments: output directory, length, transverse mesh step, rise (all in um).
args = argv();
out = args{1}; len = str2double(args{2}); ds = str2double(args{3});
rise = str2double(args{4});
% Optional arguments select the excited end, pulse and port geometry.
round_ports = numel(args)>6 && strcmp(args{7},'round');
active = 1;
if numel(args)>4, active = str2double(args{5}); end
if exist(out,'dir'), error('Choose a fresh output directory'); end
mkdir(out);
addpath('/usr/share/openEMS/matlab','/usr/share/CSXCAD/matlab');
FDTD = InitFDTD('NrTS',36000,'EndCriteria',1e-6,'OverSampling',10);
if numel(args)>5 && strcmp(args{6},"ricker")
  FDTD = SetCustomExcite(FDTD,100e9,"(1-2*(t/1e-11-5)^2)*exp(-1*(t/1e-11-5)^2)");
elseif numel(args)>5 && strcmp(args{6},"bipolar")
  FDTD = SetCustomExcite(FDTD,90e9,"(t/1e-11-5)*exp(-1*(t/1e-11-5)^2)");
else
  FDTD = SetGaussExcite(FDTD,0,50e9);
end
FDTD = SetBoundaryCond(FDTD,{'PML_8','PML_8','PML_8','PML_8','PEC','PML_8'});
CSX = InitCSX();
h = 100; radius = 15;
padding = cumsum(min(80,ds*1.25.^(1:20)));
dx = 20;
if round_ports, dx = 10; end
ax = cumsum(min(80,dx*1.25.^(1:15)));
if round_ports, ax = [dx dx+ax]; end
mesh.x = [-fliplr(ax) 0:dx:len len+ax];
mesh.y = [-40-fliplr(padding) -40:ds:40 40+padding];
mesh.z = [0:ds:(h+rise+40) (h+rise+40)+padding];
CSX = DefineRectGrid(CSX,1e-6,mesh);
CSX = AddMetal(CSX,'wire');
if rise == 0
  CSX = AddCylinder(CSX,'wire',10,[0 0 h],[len 0 h],radius);
else
  points = [0 0 h];
  for p = {[0 h; 0 h+0.76*rise; 0.055*len h+rise; 0.19*len h+rise], ...
           [0.19*len h+rise; 0.45*len h+rise; 0.81*len h+0.40*rise; len h]}
    for t = (1:16)/16
      u = 1-t;
      v = [u^3 3*t*u^2 3*t^2*u t^3]*p{1};
      points(end+1,:) = [v(1) 0 v(2)];
    end
  end
  for i = 2:rows(points)
    CSX = AddCylinder(CSX,'wire',10,points(i-1,:),points(i,:),radius);
    if i < rows(points), CSX = AddSphere(CSX,'wire',10,points(i,:),radius); end
  end
end
for k = 1:2
  x = (k-1)*len;
  if round_ports
    CSX = AddCylinder(CSX,'wire',10,[x 0 20],[x 0 h],radius);
    [CSX,port{k}] = AddLumpedPort(CSX,5,k,50,[x-10 -10 0],[x+10 10 20],[0 0 1],k==active);
  else
    CSX = AddBox(CSX,'wire',10,[x 0 40],[x 0 h]);
    [CSX,port{k}] = AddLumpedPort(CSX,5,k,50,[x 0 0],[x 0 40],[0 0 1],k==active);
  end
end
WriteOpenEMS(fullfile(out,'case.xml'),FDTD,CSX);
cd(out);
assert(system('openEMS case.xml --numThreads=3')==0);
freq = [1 2 5]*1e9;
port = calcPort(port,'.',freq);
s11 = port{active}.uf.ref ./ port{active}.uf.inc;
s21 = port{3-active}.uf.ref ./ port{active}.uf.inc;
% Mirror-symmetric straight fixture only. The arched fixture is asymmetric.
B = 50*((1+s11).^2-s21.^2)./(2*s21);
Y = ((1-s11).^2-s21.^2)./(100*s21);
if rise==0
  result = [freq;imag(B)./(2*pi*freq)*1e9;imag(Y)./(2*pi*freq)*1e15;abs(s11);abs(s21)]';
else
  result = [freq;real(s11);imag(s11);real(s21);imag(s21)]';
end
assert(all(isfinite(result(:))));
disp(result);
dlmwrite('result.csv',result,'precision',12);
