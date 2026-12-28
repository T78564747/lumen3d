# Rate equation

In chemistry, the **rate equation** (also known as the **rate law** or **empirical differential rate equation**) is an empirical differential mathematical expression for the reaction rate of a given reaction in terms of concentrations of chemical species and constant parameters (normally rate coefficients and partial orders of reaction) only. For many reactions, the initial rate is given by a power law such as
$$
v_0\; =\; k[\mathrm{A}]^x[\mathrm{B}]^y
$$

where  and  are the molar concentrations of the species  and  usually in moles per liter (molarity, ). The exponents  and  are the partial *orders of reaction* for  and , respectively, and the *overall* reaction order is the sum of the exponents. These are often positive integers, but they may also be zero, fractional, or negative. The **order of reaction** is a number which quantifies the degree to which the rate of a chemical reaction depends on concentrations of the reactants. In other words, the order of reaction is the exponent to which the concentration of a particular reactant is raised. The constant  is the **reaction rate constant** or ***rate coefficient*** and at very few places **velocity constant** or **specific rate of reaction**. Its value may depend on conditions such as temperature, ionic strength, surface area of an adsorbent, or light irradiation. If the reaction goes to completion, the rate equation for the reaction rate $v\; =\; k[\ce{A}]^x[\ce{B}]^y$ applies throughout the course of the reaction.

Elementary (single-step) reactions and reaction steps have reaction orders equal to the stoichiometric coefficients for each reactant. The overall reaction order, i.e. the sum of stoichiometric coefficients of reactants, is always equal to the molecularity of the elementary reaction. However, complex (multi-step) reactions may or may not have reaction orders equal to their stoichiometric coefficients. This implies that the order and the rate equation of a given reaction cannot be reliably deduced from the stoichiometry and must be determined experimentally, since an unknown reaction mechanism could be either elementary or complex. When the experimental rate equation has been determined, it is often of use for deduction of the reaction mechanism.

In highly dilute solutions, such as at concentrations below the micromolar level, molecular collisions are primarily governed by diffusion. Under these conditions, the apparent reaction order deviates from the stoichiometric expectation because reactant molecules require additional time to traverse longer distances before encountering one another. This behavior can be described by Fick's laws of diffusion and is consistent with fractal reaction kinetics, which yield fractional reaction orders.

The rate equation of a reaction with an assumed multi-step mechanism can often be derived theoretically using quasi-steady state assumptions from the underlying elementary reactions, and compared with the experimental rate equation as a test of the assumed mechanism. The equation may involve a fractional order, and may depend on the concentration of an intermediate species.

A reaction can also have an *undefined* reaction order with respect to a reactant if the rate is not simply proportional to some power of the concentration of that reactant; for example, one cannot talk about reaction order in the rate equation for a bimolecular reaction between adsorbed molecules:
$$
v_0=k \frac{K_1K_2C_AC_B}{(1+K_1C_A+K_2C_B)^2}.
$$

## Definition

Consider a typical chemical reaction in which two reactants A and B combine to form a product C:
$$
\ce{{A} + {2B} -> {3C}}.
$$
This can also be written
$$
-\mathrm{A} - 2\mathrm{B} + 3\mathrm{C} = 0.
$$
The prefactors −1, −2 and 3 (with negative signs for reactants because they are consumed) are known as stoichiometric coefficients. One molecule of A combines with two of B to form 3 of C, so if we use the symbol [X] for the molar concentration of chemical X,
$$
-\frac{d[\mathrm{A}]}{dt} = - \frac{1}{2} \frac{d[\mathrm{B}]}{dt} = \frac{1}{3} \frac{d[\mathrm{C}]}{dt}.
$$

If the reaction takes place in a closed system at constant temperature and volume, without a build-up of reaction intermediates, the *reaction rate* $v$ is defined as

$$
v = \frac{1}{\nu_i} \frac{d[\mathrm{X}_i]}{dt},
$$
where  is the stoichiometric coefficient for chemical X*i*, with a negative sign for a reactant.

The initial reaction rate $v_0 = v_{t = 0}$ has some functional dependence on the concentrations of the reactants,

$$
v_0 = f\left([\mathrm{A}], [\mathrm{B}], \ldots\right),
$$
and this dependence is known as the *rate equation* or *rate law*. This law generally cannot be deduced from the chemical equation and must be determined by experiment.

## Power laws
A common form for the rate equation is a power law:
$$
v_0 = k[\ce A]^x[\ce B]^y \cdots
$$
The constant  is called the *rate constant*. The exponents, which can be fractional, are called *partial orders of reaction* and their sum is the overall order of reaction.

In a dilute solution, an elementary reaction (one having a single step with a single transition state) is empirically found to obey the law of mass action. This predicts that the rate depends only on the concentrations of the reactants, raised to the powers of their stoichiometric coefficients.

The **differential rate equation** for an elementary reaction using mathematical product notation is:
$$
-{d\over dt}[\text{Reactants}] = k \prod_i [\text{Reactants}_i]
$$

Where:
- $-{d\over dt}[\text{Reactants}]$ is the rate of change of reactant concentration with respect to time.
- k is the rate constant of the reaction.
- $\prod_i [\text{Reactants}_i]$ represents the concentrations of the reactants, raised to the powers of their stoichiometric coefficients and multiplied together.

### Determination of reaction order

#### Method of initial rates
The natural logarithm of the power-law rate equation is
$$
\ln v_0 = \ln k + x\ln[\ce A] + y\ln[\ce B] + \cdots
$$
This can be used to estimate the order of reaction of each reactant. For example, the initial rate can be measured in a series of experiments at different initial concentrations of reactant  with all other concentrations  kept constant, so that
$$
\ln v_0 = x\ln[\ce A] + \textrm{constant}.
$$
The slope of a graph of  as a function of $\ln [\ce A]$ then corresponds to the order  with respect to reactant .

However, this method is not always reliable because
- measurement of the initial rate requires accurate determination of small changes in concentration in short times (compared to the reaction half-life) and is sensitive to errors, and
- the rate equation will not be completely determined if the rate also depends on substances not present at the beginning of the reaction, such as intermediates or products.

#### Integral method
The tentative rate equation determined by the method of initial rates is therefore normally verified by comparing the concentrations measured over a longer time (several half-lives) with the integrated form of the rate equation; this assumes that the reaction goes to completion.

For example, the integrated rate law for a first-order reaction is

$$
\ln{[\ce A]} = -kt + \ln{[\ce A]_0},
$$

where  is the concentration at time  and  is the initial concentration at zero time. The first-order rate law is confirmed if $\ln{[\ce A]}$ is in fact a linear function of time. In this case the rate constant  is equal to the slope with sign reversed.

#### Method of flooding

The partial order with respect to a given reactant can be evaluated by the method of flooding (or of isolation) of Ostwald. In this method, the concentration of one reactant is measured with all other reactants in large excess so that their concentration remains essentially constant. For a reaction  with rate law $v_0 = k \cdot [{\rm A}]^x \cdot [{\rm B}]^y,$ the partial order  with respect to  is determined using a large excess of . In this case

$v_0 = k' \cdot [{\rm A}]^x$ with $k' = k  \cdot [{\rm B}]^y,$

and  may be determined by the integral method. The order  with respect to  under the same conditions (with  in excess) is determined by a series of similar experiments with a range of initial concentration  so that the variation of  can be measured.

### Zero order
For zero-order reactions, the reaction rate is independent of the concentration of a reactant, so that changing its concentration has no effect on the rate of the reaction. Thus, the concentration changes linearly with time. The rate law for zero order reaction is

$-{d[A] \over dt} = k[A]^0 = k,$

The unit of ***k*** is ***mol dm−3 s−1***. This may occur when there is a bottleneck which limits the number of reactant molecules that can react at the same time, for example if the reaction requires contact with an enzyme or a catalytic surface.

Many enzyme-catalyzed reactions are zero order, provided that the reactant concentration is much greater than the enzyme concentration which controls the rate, so that the enzyme is *saturated*. For example, the biological oxidation of ethanol to acetaldehyde by the enzyme liver alcohol dehydrogenase (LADH) is zero order in ethanol.

Similarly, reactions with heterogeneous catalysis can be zero order if the catalytic surface is saturated. For example, the decomposition of phosphine () on a hot tungsten surface at high pressure is zero order in phosphine, which decomposes at a constant rate.

In homogeneous catalysis zero order behavior can come about from reversible inhibition. For example, ring-opening metathesis polymerization using third-generation Grubbs catalyst exhibits zero order behavior in catalyst due to the reversible inhibition that occurs between pyridine and the ruthenium center.

### First order
A *first order reaction* depends on the concentration of only one reactant (a *unimolecular reaction*). Other reactants can be present, but their concentration has no effect on the rate. The rate law for a first order reaction is
$$
-\frac{d[\ce A]}{dt} = k[\ce A],
$$
The unit of ***k***  is **s−1**. Although not affecting the above math, the majority of first order reactions proceed via intermolecular collisions. Such collisions, which contribute the energy to the reactant, are necessarily second order. However according to the Lindemann mechanism the reaction consists of two steps: the bimolecular collision which is second order and the reaction of the energized molecule which is unimolecular and first order. The rate of the overall reaction depends on the slowest step, so the overall reaction will be first order when the reaction of the energized reactant is slower than the collision step.

The half-life is independent of the starting concentration and is given by $t_{1/2} = \frac{\ln{(2)}}{k}$. The mean lifetime is *τ* = 1/*k*.

Examples of such reactions are:
- 2N2O5 -> 4NO2 + O2
- [CoCl(NH3)5]^2+ +  H2O -> [Co(H2O)(NH3)5]^3+  +  Cl-
- H2O2 -> H2O  + 1/2O2

In organic chemistry, the class of SN1 (nucleophilic substitution unimolecular) reactions consists of first-order reactions. For example, in the reaction of aryldiazonium ions with nucleophiles in aqueous solution, , the rate equation is $v_0 = k[\ce{ArN2+}],$ where Ar indicates an aryl group.

### Second order
A reaction is said to be second order when the overall order is two. The rate of a second-order reaction may be proportional to one concentration squared, $v_0 = k [\ce A]^2,$ or (more commonly) to the product of two concentrations, $v_0 = k[\ce A][\ce B].$ As an example of the first type, the reaction  is second-order in the reactant  and zero order in the reactant CO. The observed rate is given by $v_0 = k [\ce{NO2}]^2,$ and is independent of the concentration of CO.

For the rate proportional to a single concentration squared, the time dependence of the concentration is given by
$$
\frac{1}{\ce{[A]}} = \frac{1}{\ce{[A]0}} + kt.
$$
The unit of ***k*** is **mol−1 dm3 s−1**.

The time dependence for a rate proportional to two unequal concentrations is
$$
\frac{\ce{[A]}}{\ce{[B]}} = \frac{\ce{[A]0}}{\ce{[B]0}} e^{\left(\ce{[A]0} - \ce{[B]0}\right) kt};
$$
if the concentrations are equal, they satisfy the previous equation.

The second type includes nucleophilic addition-elimination reactions, such as the alkaline hydrolysis of ethyl acetate:
CH3COOC2H5 + OH- -> CH3COO- + C2H5OH

This reaction is first-order in each reactant and second-order overall:
$$
v_0 = k [\ce{CH3COOC2H5}][\ce{OH-}]
$$

If the same hydrolysis reaction is catalyzed by imidazole, the rate equation becomes
$$
v_0 = k[\text{imidazole}][\ce{CH3COOC2H5}].
$$
The rate is first-order in one reactant (ethyl acetate), and also first-order in imidazole, which as a catalyst does not appear in the overall chemical equation.

Another well-known class of second-order reactions are the SN2 (bimolecular nucleophilic substitution) reactions, such as the reaction of n-butyl bromide with sodium iodide in acetone:

CH3CH2CH2CH2Br + NaI -> CH3CH2CH2CH2I + NaBr(v)

This same compound can be made to undergo a bimolecular (E2) elimination reaction, another common type of second-order reaction, if the sodium iodide and acetone are replaced with sodium tert-butoxide as the salt and tert-butanol as the solvent:

{CH3CH2CH2CH2Br} + NaO\mathit{t}-Bu -> {CH3CH2CH=CH2} + {NaBr} + HO\mathit{t}-Bu

### Pseudo-first order
If the concentration of a reactant remains constant (because it is a catalyst, or because it is in great excess with respect to the other reactants), its concentration can be included in the rate constant, leading to a *pseudo–first-order* (or occasionally pseudo–second-order) rate equation. For a typical second-order reaction with rate equation $v_0 = k[\ce A][\ce B],$ if the concentration of reactant B is constant then $v_0 = k[\ce{A}][\ce{B}] = k'[\ce{A}],$ where the pseudo–first-order rate constant $k' = k[\ce B].$ The second-order rate equation has been reduced to a pseudo–first-order rate equation, which makes the treatment to obtain an integrated rate equation much easier.

One way to obtain a pseudo-first order reaction is to use a large excess of one reactant (say, [B]≫[A]) so that, as the reaction progresses, only a small fraction of the reactant in excess (B) is consumed, and its concentration can be considered to stay constant. For example, the hydrolysis of esters by dilute mineral acids follows pseudo-first order kinetics, where the concentration of water is constant because it is present in large excess:
CH3COOCH3 + H2O -> CH3COOH + CH3OH

The hydrolysis of sucrose () in acid solution is often cited as a first-order reaction with rate $v_0 = k[\ce{C12H22O11}].$ The true rate equation is third-order, $v_0 = k[\ce{C12H22O11}][\ce{H+}][\ce{H2O}];$ however, the concentrations of both the catalyst  and the solvent  are normally constant, so that the reaction is pseudo–first-order.

### Summary for reaction orders 0, 1, 2, and ''n''

Elementary reaction steps with order 3 (called *ternary reactions*) are rare and unlikely to occur. However, overall reactions composed of several elementary steps can, of course, be of any (including non-integer) order.

Here  stands for concentration in molarity (mol · L−1),  for time, and  for the reaction rate constant. The half-life of a first-order reaction is often expressed as *t*1/2 = 0.693/*k* (as ln(2)≈0.693).

### Fractional order
In fractional order reactions, the order is a non-integer, which often indicates a  chemical chain reaction or other complex reaction mechanism. For example, the pyrolysis of acetaldehyde () into methane and carbon monoxide proceeds with an order of 1.5 with respect to acetaldehyde: $v_0 = k[\ce{CH3CHO}]^{3/2}.$ The decomposition of phosgene () to carbon monoxide and chlorine has order 1 with respect to phosgene itself and order 0.5 with respect to chlorine: $v_0 = k \ce{[COCl2] [Cl2]}^{1/2}.$

The order of a chain reaction can be rationalized using the steady state approximation for the concentration of reactive intermediates such as free radicals. For the pyrolysis of acetaldehyde, the Rice-Herzfeld mechanism  is

;Initiation   :CH3CHO -> .CH3 + .CHO
;Propagation  :.CH3 + CH3CHO -> CH3CO. + CH4
CH3CO. -> .CH3 + CO
;Termination  :2 .CH3 -> C2H6
where • denotes a free radical. To simplify the theory, the reactions of the  to form a second  are ignored.

In the steady state, the rates of formation and destruction of methyl radicals are equal, so that

$$
\frac{d[\ce{.CH3}]}{dt} = k_i[\ce{CH3CHO}]-k_t[\ce{.CH3}]^2 = 0 ,
$$

so that the concentration of methyl radical satisfies

[.CH3] \quad\propto \quad[CH3CHO]^{1/2}.

The reaction rate equals the rate of the propagation steps which form the main reaction products  and CO:
$$
v_0 = \frac{d[\ce{CH4}]}{dt}|_0 = k_p\ce{[.CH3][CH3CHO]} \quad\propto \quad\ce{[CH3CHO]^{3/2}}
$$
in agreement with the experimental order of 3/2.

In highly diluted solutions, such as at concentrations below the micromolar level, molecular collisions are primarily governed by diffusion. Under these conditions, the apparent reaction order deviates from the stoichiometric expectation because reactant molecules require additional time to traverse longer distances before encountering one another. This behavior can be described by Fick's laws of diffusion and is consistent with fractal reaction kinetics, which yield fractional reaction orders.

## Complex laws
### Mixed order
More complex rate laws have been described as being *mixed order* if they approximate to the laws for more than one order at different concentrations of the chemical species involved. For example, a rate law of the form $v_0 = k_1[A]+k_2[A]^2$ represents concurrent first order and second order reactions (or more often concurrent pseudo-first order and second order) reactions, and can be described as mixed first and second order. For sufficiently large values of [A] such a reaction will approximate second order kinetics, but for smaller [A] the kinetics will approximate first  order (or pseudo-first order). As the reaction progresses, the reaction can change from second order to first order as reactant is consumed.

Another type of mixed-order rate law has a denominator of two or more terms, often because the identity of the rate-determining step depends on the values of the concentrations. An example is the oxidation of an alcohol to a ketone by hexacyanoferrate (III) ion [Fe(CN)63&minus;] with ruthenate (VI) ion (RuO42−) as catalyst. For this reaction, the rate of disappearance of hexacyanoferrate (III) is  $v_0 = \frac{[\text{Fe(CN)}_6^{3-}]}{k_\alpha + k_\beta [\text{Fe(CN)}_6^{3-}]}$

This is zero-order with respect to hexacyanoferrate (III) at the onset of the reaction (when its concentration is high and the ruthenium catalyst is quickly regenerated), but changes to first-order when its concentration decreases and the regeneration of catalyst becomes rate-determining.

Notable mechanisms with mixed-order rate laws with two-term denominators include:
- Michaelis–Menten kinetics for enzyme-catalysis: first-order in substrate (second-order overall) at low substrate concentrations, zero order in substrate (first-order overall) at higher substrate concentrations; and
- the Lindemann mechanism for unimolecular reactions: second-order at low pressures, first-order at high pressures.

### Negative order
A reaction rate can have a negative partial order with respect to a substance. For example, the conversion of ozone (O3) to oxygen follows the rate equation $v_0 =k\ce{[O_3]^2}\ce{[O_2]^{-1}}$ in an excess of oxygen. This corresponds to second order in ozone and order (−1) with respect to oxygen.

When a partial order is negative, the overall order is usually considered as undefined. In the above example, for instance, the reaction is not described as first order even though the sum of the partial orders is $2 + (-1) = 1$, because the rate equation is more complex than that of a simple first-order reaction.

## Opposed reactions

A pair of forward and reverse reactions may occur simultaneously with comparable speeds. For example, A and B react into products P and Q and vice versa (*a, b, p*, and *q* are the stoichiometric coefficients):

{\mathit{a}A} + {\mathit{b}B}  {\mathit{p}P} + {\mathit{q}Q}

The reaction rate expression for the above reactions (assuming each one is elementary) can be written as:

$$
v = k_1 [\ce A]^a[\ce B]^b - k_{-1} [\ce P]^p[\ce Q]^q
$$

where: *k*1 is the rate coefficient for the reaction that consumes A and B; *k*−1 is the rate coefficient for the backwards reaction, which consumes P and Q and produces A and B.

The constants *k*1 and *k*−1 are related to the equilibrium coefficient for the reaction (K) by the following relationship (set *v*=0 in balance):

$$
\begin{align}
& k_1 [\ce A]^a[\ce B]^b = k_{-1} [\ce P]^p[\ce Q]^q \\[8pt]
& K =  \frac{[\ce P]^p[\ce Q]^q}{[\ce A]^a[\ce B]^b} = \frac{k_1}{k_{-1}}
\end{align}
$$

### Simple example

In a simple equilibrium between two species:

A  P

where the reaction starts with an initial concentration of reactant A, [A]0, and an initial concentration of 0 for product P at time *t*=0.

Then the equilibrium constant *K* is expressed as:

$$
K \ \stackrel{\mathrm{def}}{=}\  \frac{k_{1}}{k_{-1}} = \frac{\left[\ce P\right]_e} {\left[\ce A\right]_e}
$$

where $[\ce A]_e$ and $[\ce P]_e$ are the concentrations of A and P at equilibrium, respectively.

The concentration of A at time *t*, $[\ce A]_t$, is related to the concentration of P at time *t*, $[\ce P]_t$, by the equilibrium reaction equation:

[A]_\mathit{t} = [A]0 - [P]_\mathit{t}

The term [P]0 is not present because, in this simple example, the initial concentration of P is 0.

This applies even when time *t* is at infinity; i.e., equilibrium has been reached:

[A]_\mathit{e} = [A]0 - [P]_\mathit{e}

then it follows, by the definition of *K*, that

$$
[\ce P]_e = \frac{k_{1}}{k_1+k_{-1}}\ce{[A]0}
$$

and, therefore,

$$
\ [\ce A]_e = \ce{[A]0} - [\ce P]_e = \frac{k_{-1}}{k_1+k_{-1}}\ce{[A]0}
$$

These equations allow us to uncouple the system of differential equations, and allow us to solve for the concentration of A alone.

The reaction equation was given previously as:

$$
v = k_1 [\ce A]^a[\ce B]^b - k_{-1} [\ce P]^p[\ce Q]^q
$$

For  A  P  this is simply

$$
-\frac{d[\ce A]}{dt} = k_1 [\ce A]_t - k_{-1} [\ce P]_t
$$

The derivative is negative because this is the rate of the reaction going from A to P, and therefore the concentration of A is decreasing. To simplify notation, let *x* be $[\ce A]_t$, the concentration of A at time *t*. Let $x_e$ be the concentration of A at equilibrium. Then:

$$
\begin{align}
 -\frac{d[\ce A]}{dt} &= {k_1 [\ce A]_t} - {k_{-1} [\ce P]_t}\\[8pt]
 -\frac{dx}{dt} &= {k_1 x} - {k_{-1} [\ce P]_t}\\[8pt]
  &= {k_1 x} - {k_{-1} (\ce{[A]0} - x)}\\[8pt]
  &= {(k_1 + k_{-1})x} - {k_{-1} \ce{[A]0}}
\end{align}
$$

Since:

$$
k_1 + k_{-1} = k_{-1} \frac{\ce{[A]0}}{x_e}
$$

the reaction rate becomes:

$$
\frac{dx}{dt} = \frac{k_{-1}\ce{[A]0}}{x_e} (x_e - x)
$$

which results in:

$$
\ln \left(\frac{\ce{[A]0} - [\ce A]_e}{[\ce A]_t-[\ce A]_e}\right) = (k_1 + k_{-1})t
$$

A plot of the negative natural logarithm of the concentration of A in time minus the concentration at equilibrium versus time *t* gives a straight line with slope *k1* + *k−1*. By measurement of [A]*e* and [P]*e* the values of *K* and the two reaction rate constants will be known.

### Generalization of simple example

If the concentration at the time *t* = 0 is different from above, the simplifications above are invalid, and a system of differential equations must be solved. However, this system can also be solved exactly to yield the following generalized expressions:

$$
\begin{align}
& \left[ \ce A \right]=\ce{[A]0}\frac{1}{k_{1}+k_{-1}}\left( k_{-1}+k_{1}e^{-\left( k_{1}+k_{-1} \right)t} \right)+\ce{[P]0}\frac{k_{-1}}{k_{1}+k_{-1}}\left( 1-e^{-\left( k_{1}+k_{-1} \right)t} \right) \\[8pt]
& \left[ \ce P \right]=\ce{[A]0}\frac{k_{1}}{k_{1}+k_{-1}}\left( 1-e^{-\left( k_{1}+k_{-1} \right)t} \right)+\ce{[P]0}\frac{1}{k_{1}+k_{-1}}\left( k_{1}+k_{-1}e^{-\left( k_{1}+k_{-1} \right)t} \right)
\end{align}
$$

When the equilibrium constant is close to unity and the reaction rates very fast for instance in conformational analysis of molecules, other methods are required for the determination of rate constants for instance by complete lineshape analysis in NMR spectroscopy.

## Consecutive reactions
If the rate constants for the following reaction are $k_1$ and $k_2$;  A -> B -> C , then the rate equation is:

For reactant A: $\frac{d[\ce A]}{dt} =  -k_1 [\ce A]$
For reactant B: $\frac{d[\ce B]}{dt} =  k_1 [\ce A] - k_2 [\ce B]$
For product C: $\frac{d[\ce C]}{dt} =  k_2 [\ce B]$

With the individual concentrations scaled by the total population of reactants to become probabilities, linear systems of differential equations such as these can be formulated as a master equation. The differential equations can be solved analytically and the integrated rate equations are

$$
[\ce A]=\ce{[A]0} e^{-k_1 t}
$$

$$
\left[ \ce B \right]= \begin{cases}
   \ce{[A]0}\frac{k_{1}}{k_{2}-k_{1}}\left( e^{-k_{1}t}-e^{-k_{2}t} \right)+\ce{[B]0}e^{-k_{2}t}& k_{1}\ne k_{2}  \\
   \ce{[A]0}k_{1}te^{-k_{1}t}+\ce{[B]0}e^{-k_{1}t} & \text{otherwise}  \\
\end{cases}
$$

$$
\left[ \ce C \right]= \begin{cases}
   \ce{[A]0}\left( 1+\frac{k_{1}e^{-k_{2}t}-k_{2}e^{-k_{1}t}}{k_{2}-k_{1}} \right)+\ce{[B]0}\left( 1-e^{-k_{2}t} \right)+\ce{[C]0} & k_{1}\ne k_{2}  \\
   \ce{[A]0}\left( 1-e^{-k_{1}t}-k_{1}te^{-k_{1}t} \right)+\ce{[B]0}\left( 1-e^{-k_{1}t} \right)+\ce{[C]0} & \text{otherwise}  \\
\end{cases}
$$

The steady state approximation leads to very similar results in an easier way.

## Parallel or competitive reactions

When a substance reacts simultaneously to give two different products, a parallel or competitive reaction is said to take place.

### Two first order reactions

A -> B  and  A -> C , with constants $k_1$ and $k_2$ and rate equations $-\frac{d[\ce A]}{dt}=(k_1+k_2)[\ce A]$;   $\frac{d[\ce B]}{dt}=k_1[\ce A]$   and   $\frac{d[\ce C]}{dt}=k_2[\ce A]$

The integrated rate equations are then $[\ce A] = \ce{[A]0} e^{-(k_1+k_2)t}$; $[\ce B] = \frac{k_1}{k_1+k_2}\ce{[A]0} \left(1 - e^{-(k_1+k_2)t}\right)$ and
$[\ce C] = \frac{k_2}{k_1+k_2}\ce{[A]0} \left(1 - e^{-(k_1+k_2)t}\right)$.

One important relationship in this case is $\frac{\ce{[B]}}{\ce{[C]}}=\frac{k_1}{k_2}$

### One first order and one second order reaction

This can be the case when studying a bimolecular reaction and a simultaneous hydrolysis (which can be treated as pseudo order one) takes place: the hydrolysis complicates the study of the reaction kinetics, because some reactant is being "spent" in a parallel reaction. For example, A reacts with R to give our product C, but meanwhile the hydrolysis reaction takes away an amount of A to give B, a byproduct: A + H2O -> B  and A + R -> C . The rate equations are: $\frac{d[\ce B]}{dt}=k_1\ce{[A][H2O]}=k_1'[\ce A]$ and $\frac{d[\ce C]}{dt}=k_2\ce{[A][R]}$, where $k_1'$ is the pseudo first order constant.

The integrated rate equation for the main product [C] is $\ce{[C]=[R]0} \left [ 1-e^{-\frac{k_2}{k_1'}\ce{[A]0} \left(1-e^{-k_1't}\right)} \right ]$, which is equivalent to $\ln \frac{\ce{[R]0}}{\ce{[R]0-[C]}}=\frac{k_2\ce{[A]0}}{k_1'}\left(1 - e^{-k_1't}\right)$. Concentration of B is related to that of C through $[\ce B]=-\frac{k_1'}{k_2} \ln \left ( 1 - \frac{\ce{[C]}}{\ce{[R]0}} \right )$

The integrated equations were analytically obtained but during the process it was assumed that $\ce{[A]0} - \ce{[C]}\approx \ce{[A]0}$. Therefore, previous equation for [C] can only be used for low concentrations of [C] compared to [A]0

## Stoichiometric reaction networks
The most general description of a chemical reaction network considers a number $N$ of distinct chemical species reacting via $R$ reactions.
The chemical equation of the $j$-th reaction can then be written in the generic form

$$
r_{1j} \ce X_1 + r_{2j} \ce X_2 + \cdots + r_{Nj} \ce X_{N} \ce{->[k_j]} \ p_{1j} \ce X_{1} + \ p_{2j} \ce X_{2} + \cdots + p_{Nj} \ce X_{N},
$$

which is often written in the equivalent form

$$
\sum_{i=1}^{N} r_{ij} \ce X_i \ce{->[k_j]} \sum_{i=1}^{N}\ p_{ij} \ce X_{i}.
$$

Here

- $j$ is the reaction index running from 1 to $R$,
- $\ce X_i$ denotes the $i$-th chemical species,
- $k_j$ is the rate constant of the $j$-th reaction and
- $r_{ij}$ and $p_{ij}$ are the stoichiometric coefficients of reactants and products, respectively.

The rate of such a reaction can be inferred by the law of mass action

$$
f_j([\mathbf X]) = k_j \prod_{z=1}^N [\ce X_z]^{r_{zj}}
$$

which denotes the flux of molecules per unit time and unit volume. Here ([\mathbf X])=([X1], [X2], \ldots ,[X_\mathit{N}]) is the vector of concentrations. This definition includes the elementary reactions:

; zero order reactions
for which $r_{zj}=0$ for all $z$,
; first order reactions
for which $r_{zj}=1$ for a single $z$,
; second order reactions
for which $r_{zj}=1$ for exactly two $z$; that is, a bimolecular reaction, or $r_{zj} = 2$ for a single $z$; that is, a dimerization reaction.

Each of these is discussed in detail below. One can define the stoichiometric matrix
$$
N_{ij}=p_{ij}-r_{ij},
$$
denoting the net extent of molecules of $i$ in reaction $j$. The reaction rate equations can then be written in the general form

$$
\frac{d [\ce X_i]}{dt} =\sum_{j=1}^{R} N_{ij} f_j([\mathbf X]).
$$

This is the product of the stoichiometric matrix and the vector of reaction rate functions.
Particular simple solutions exist in equilibrium, $\frac{d [\ce X_i]}{dt}=0$, for systems composed of merely reversible reactions. In this case, the rate of the forward and backward reactions are equal, a principle called detailed balance. Detailed balance is a property of the stoichiometric matrix $N_{ij}$ alone and does not depend on the particular form of the rate functions $f_j$. All other cases where detailed balance is violated are commonly studied by flux balance analysis, which has been developed to understand metabolic pathways.

## General dynamics of unimolecular conversion

For a general unimolecular reaction involving interconversion of $N$ different species, whose concentrations at time $t$ are denoted by $X_1(t)$ through $X_N(t)$, an analytic form for the time-evolution of the species can be found. Let the rate constant of conversion from species $X_i$ to species $X_j$ be denoted as $k_{ij}$, and construct a rate-constant matrix $K$ whose entries are the $k_{ij}$.

Also, let $X(t) = (X_1(t), X_2(t), \ldots,X_N(t))^T$ be the vector of concentrations as a function of time.

Let $J=(1,1,1,\ldots,1)^T$ be the vector of ones.

Let $I$ be the $N \times N$ identity matrix.

Let $\operatorname{diag}$ be the function that takes a vector and constructs a diagonal matrix whose on-diagonal entries are those of the vector.

Let $\mathcal{L}^{-1}$ be the inverse Laplace transform from $s$ to $t$.

Then the time-evolved state $X(t)$ is given by

$$
X(t) = \mathcal{L}^{-1}[(sI + \operatorname{diag}(KJ)-K^T)^{-1}X(0)],
$$
thus providing the relation between the initial conditions of the system and its state at time $t$.
